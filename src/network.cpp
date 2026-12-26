#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <iphlpapi.h>
#include <wlanapi.h>
#include <vector>
#include <cstring>

struct Sample {
    UINT64 received, sent, speed, index;
    ULONG signal, channel;
    char gateway[48], local[48], dns[48], ssid[33];
    bool wireless;
    char dhcp[48], security[24], protocol[16];
    UINT64 transmit;
};

static_assert(sizeof(Sample) == 320 && offsetof(Sample, transmit) == 312);
static void address(const SOCKET_ADDRESS& value, char* out) {
    if (value.lpSockaddr && value.lpSockaddr->sa_family == AF_INET)
        InetNtopA(AF_INET, &reinterpret_cast<sockaddr_in*>(value.lpSockaddr)->sin_addr, out, 48);
}

static void radio(const GUID& id, Sample& out) {
    HANDLE client{};
    DWORD version{}, size{};
    if (WlanOpenHandle(2, nullptr, &version, &client)) return;
    void* data{};
    if (!WlanQueryInterface(client, &id, wlan_intf_opcode_current_connection, nullptr, &size, &data, nullptr)) {
        const auto& connection = *static_cast<WLAN_CONNECTION_ATTRIBUTES*>(data);
        const auto& a = connection.wlanAssociationAttributes;
        switch (a.dot11PhyType) {
            case dot11_phy_type_ht: strcpy_s(out.protocol, "Wi-Fi 4"); break;
            case dot11_phy_type_vht: strcpy_s(out.protocol, "Wi-Fi 5"); break;
            case dot11_phy_type_he: strcpy_s(out.protocol, "Wi-Fi 6"); break;
            case dot11_phy_type_eht: strcpy_s(out.protocol, "Wi-Fi 7"); break;
        }
        switch (connection.wlanSecurityAttributes.dot11AuthAlgorithm) {
            case DOT11_AUTH_ALGO_80211_OPEN: strcpy_s(out.security, "Open"); break;
            case DOT11_AUTH_ALGO_WPA_PSK: strcpy_s(out.security, "WPA Personal"); break;
            case DOT11_AUTH_ALGO_RSNA_PSK: strcpy_s(out.security, "WPA2 Personal"); break;
            case DOT11_AUTH_ALGO_RSNA: strcpy_s(out.security, "WPA2 Enterprise"); break;
            case DOT11_AUTH_ALGO_WPA3_SAE: strcpy_s(out.security, "WPA3 Personal"); break;
            case DOT11_AUTH_ALGO_OWE: strcpy_s(out.security, "Enhanced Open"); break;
        }
        out.signal = a.wlanSignalQuality;
        memcpy(out.ssid, a.dot11Ssid.ucSSID, min(a.dot11Ssid.uSSIDLength, 32UL));
        WlanFreeMemory(data);
    }
    if (!WlanQueryInterface(client, &id, wlan_intf_opcode_channel_number, nullptr, &size, &data, nullptr)) {
        out.channel = *static_cast<ULONG*>(data);
        WlanFreeMemory(data);
    }
    WlanCloseHandle(client, nullptr);
}

extern "C" bool read_network(Sample* out) {
    ULONG size = 16384;
    std::vector<BYTE> buffer(size);
    for (int retry=0; retry<3; ++retry) {
        auto head = reinterpret_cast<IP_ADAPTER_ADDRESSES*>(buffer.data());
        auto result = GetAdaptersAddresses(AF_INET, GAA_FLAG_INCLUDE_GATEWAYS, nullptr, head, &size);
        if (result == ERROR_BUFFER_OVERFLOW) { buffer.resize(size); continue; }
        if (result) return false;
        for (auto kind : {IF_TYPE_IEEE80211, IF_TYPE_ETHERNET_CSMACD}) {
            for (auto a = head; a; a = a->Next) {
                if (a->IfType != static_cast<ULONG>(kind) || a->OperStatus != IfOperStatusUp ||
                    !a->FirstGatewayAddress || !a->FirstUnicastAddress) continue;
                MIB_IF_ROW2 row{};
                row.InterfaceLuid = a->Luid;
                if (GetIfEntry2(&row)) continue;
                out->received = row.InOctets;
                out->sent = row.OutOctets;
                out->speed = row.ReceiveLinkSpeed;
                out->transmit = row.TransmitLinkSpeed;
                address(a->Dhcpv4Server, out->dhcp);
                out->index = row.InterfaceLuid.Value;
                address(a->FirstGatewayAddress->Address, out->gateway);
                address(a->FirstUnicastAddress->Address, out->local);
                if (a->FirstDnsServerAddress) address(a->FirstDnsServerAddress->Address, out->dns);
                out->wireless = kind == IF_TYPE_IEEE80211;
                if (out->wireless) radio(row.InterfaceGuid, *out);
                return true;
            }
        }
        break;
    }
    return false;
}

// Read one local browser message. The sender receives an acknowledgement only
// after the dashboard has accepted this exact snapshot.
extern "C" HANDLE receive_sync(char* data, DWORD capacity, DWORD* size) {
    HANDLE pipe = CreateNamedPipeW(LR"(\\.\pipe\Linkglass.Sync.v1)",
        PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
        PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
        1, 64, capacity, 0, nullptr);
    if (pipe == INVALID_HANDLE_VALUE) return nullptr;
    if ((ConnectNamedPipe(pipe, nullptr) || GetLastError() == ERROR_PIPE_CONNECTED)
        && ReadFile(pipe, data, capacity, size, nullptr)) return pipe;
    CloseHandle(pipe);
    return nullptr;
}
extern "C" void reply_sync(HANDLE pipe, BYTE result) {
    DWORD sent{};
    if (WriteFile(pipe, &result, 1, &sent, nullptr)) FlushFileBuffers(pipe);
    DisconnectNamedPipe(pipe);
    CloseHandle(pipe);
}

#include <icmpapi.h>
#include <winhttp.h>

struct LanEntry {
    BYTE ip[4], mac[6], state;
};
static_assert(sizeof(LanEntry) == 11);

// Only read entries Windows already learned on the selected interface.
extern "C" int lan_entries(UINT64 luid, LanEntry* rows, int capacity) {
    MIB_IPNET_TABLE2* table{};
    if (GetIpNetTable2(AF_INET, &table) != NO_ERROR) return -1;
    int n = 0;
    for (ULONG i = 0; i < table->NumEntries && n < capacity; ++i) {
        const auto& r = table->Table[i];
        if (r.InterfaceLuid.Value != luid || r.PhysicalAddressLength != 6 ||
            r.State == NlnsIncomplete || r.State == NlnsUnreachable ||
            r.State == NlnsPermanent || (r.PhysicalAddress[0] & 1)) continue;
        auto& out = rows[n++];
        memcpy(out.ip, &r.Address.Ipv4.sin_addr, 4);
        memcpy(out.mac, r.PhysicalAddress, 6);
        out.state = r.State == NlnsReachable ? 1 : 0;
    }
    FreeMibTable(table);
    return n;
}

static bool local_route(const Sample* s, IN_ADDR& gateway) {
    if (InetPtonA(AF_INET, s->gateway, &gateway) != 1) return false;
    const auto& ip = gateway.S_un.S_un_b;
    if (!(ip.s_b1 == 10 || (ip.s_b1 == 192 && ip.s_b2 == 168) ||
          (ip.s_b1 == 172 && ip.s_b2 >= 16 && ip.s_b2 <= 31))) return false;
    NET_LUID id{};
    id.Value = s->index;
    ULONG wanted{}, actual{};
    return !ConvertInterfaceLuidToIndex(&id, &wanted) &&
        !GetBestInterface(gateway.S_un.S_addr, &actual) && wanted == actual;
}

extern "C" int gateway_delay(const Sample* s) {
    IN_ADDR gateway{}, source{};
    if (!local_route(s, gateway) || InetPtonA(AF_INET, s->local, &source) != 1) return -1;
    HANDLE h = IcmpCreateFile();
    if (h == INVALID_HANDLE_VALUE) return -1;
    alignas(ICMP_ECHO_REPLY) BYTE buffer[sizeof(ICMP_ECHO_REPLY) + 64]{};
    char payload[] = "Linkglass";
    DWORD n = IcmpSendEcho2Ex(h, nullptr, nullptr, nullptr, source.S_un.S_addr,
        gateway.S_un.S_addr, payload, sizeof(payload), nullptr, buffer, sizeof(buffer), 700);
    IcmpCloseHandle(h);
    auto reply = reinterpret_cast<ICMP_ECHO_REPLY*>(buffer);
    return n && reply->Status == IP_SUCCESS && reply->Address == gateway.S_un.S_addr
        ? static_cast<int>(reply->RoundTripTime) : -1;
}

struct Http {
    HINTERNET handle;
    ~Http() { if (handle) WinHttpCloseHandle(handle); }
};

// Bounded public landing page only. Never send Windows credentials or follow redirects.
extern "C" DWORD gateway_page(const Sample* s, BYTE* out, DWORD capacity) {
    IN_ADDR gateway{};
    wchar_t host[48]{};
    if (!local_route(s,gateway) || !InetNtopW(AF_INET,&gateway,host,48)) return 0;
    Http session{WinHttpOpen(L"Linkglass",WINHTTP_ACCESS_TYPE_NO_PROXY,nullptr,nullptr,0)};
    if (!session.handle || !WinHttpSetTimeouts(session.handle,1000,1200,1200,1200)) return 0;
    Http connection{WinHttpConnect(session.handle,host,INTERNET_DEFAULT_HTTP_PORT,0)};
    if (!connection.handle) return 0;
    Http request{WinHttpOpenRequest(connection.handle,L"GET",L"/",nullptr,nullptr,nullptr,0)};
    DWORD disable = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
    if (!request.handle || !WinHttpSetOption(request.handle,WINHTTP_OPTION_DISABLE_FEATURE,&disable,sizeof(disable))
        || !WinHttpSendRequest(request.handle,nullptr,0,nullptr,0,0,0)
        || !WinHttpReceiveResponse(request.handle,nullptr)) return 0;
    DWORD code{}, size=sizeof(code);
    if (!WinHttpQueryHeaders(request.handle,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,
        nullptr,&code,&size,nullptr) || code!=200) return 0;
    DWORD total=0;
    const auto start=GetTickCount64();
    while(total<capacity && GetTickCount64()-start<1500) {
        DWORD received{};
        if (!WinHttpReadData(request.handle,out+total,capacity-total,&received) || !received) break;
        total+=received;
    }
    return total;
}
