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
