using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

// A visible first-party account window. No injected JavaScript, cookie access,
// host objects, form inspection, certificate overrides or browser extension.
sealed class JioWindow : Form {
    const string StartPage = "https://www.jio.com/selfcare/login/";
    readonly WebView2 site = new WebView2 { Dock=DockStyle.Fill };
    readonly Label message = new Label { AutoSize=true, Margin=new Padding(10,12,0,0) };
    readonly CheckBox automatic = new CheckBox { Text="Refresh every 5 minutes", AutoSize=true, Enabled=false, Margin=new Padding(10,10,0,0) };
    readonly Timer timer = new Timer { Interval=300000 };
    readonly Button home = new Button { Text="Jio home", Width=104, Height=32, Enabled=false };
    readonly Button forget = new Button { Text="Clear session", Width=118, Height=32, Enabled=false };
    string pinned;
    bool loading;

    static bool Allowed(string address) {
        Uri u;
        return Uri.TryCreate(address,UriKind.Absolute,out u) && u.Scheme=="https" && u.IsDefaultPort &&
            u.UserInfo.Length==0 && (u.IdnHost=="www.jio.com" || u.IdnHost=="jio.com");
    }
    static bool AccountView(string address) {
        if(!Allowed(address)) return false;
        string path=new Uri(address).AbsolutePath.ToLowerInvariant();
        return path.StartsWith("/selfcare/") && !path.Contains("login") && !path.Contains("logout") &&
            !path.Contains("otp") && !path.Contains("payment") &&
            (path.Contains("dashboard") || path.Contains("usage") || path.Contains("myplans") ||
             path.Contains("my-plans") || path.Contains("devices") || path.Contains("balance"));
    }
    void ResetTimer(){
        automatic.Checked=false;
        automatic.Enabled=false;
        timer.Stop();
        pinned=null;
    }
    JioWindow(){
        Text="Linkglass   /   JioFiber";
        Size=new Size(1160,820);
        MinimumSize=new Size(900,570);
        StartPosition=FormStartPosition.CenterScreen;
        BackColor=Color.FromArgb(14,22,25);
        ForeColor=Color.White;
        Font=new Font("Segoe UI",10);
        var bar=new FlowLayoutPanel{Dock=DockStyle.Top,Height=55,Padding=new Padding(6)};
        bar.Controls.AddRange(new Control[]{home,forget,automatic,message});
        Controls.Add(site);
        Controls.Add(bar);
        automatic.CheckedChanged+=delegate{
            timer.Stop();
            if(automatic.Checked && AccountView(site.CoreWebView2.Source)){
                pinned=site.CoreWebView2.Source;
                timer.Start();
            }
        };
        timer.Tick+=delegate{
            if(loading || !automatic.Checked) return;
            if(site.CoreWebView2.Source!=pinned || !AccountView(pinned)){ResetTimer();return;}
            site.CoreWebView2.Reload();
        };
        home.Click+=delegate{ResetTimer(); site.CoreWebView2.Navigate(StartPage);};
        forget.Click+=async delegate{
            ResetTimer();
            site.Visible=false;
            forget.Enabled=home.Enabled=false;
            try {
                site.CoreWebView2.Stop();
                await site.CoreWebView2.Profile.ClearBrowsingDataAsync();
                Close();
            }catch(Exception){message.Text="Could not clear browser data. Please sign out on Jio.";site.Visible=true;home.Enabled=forget.Enabled=true;}
        };
        FormClosed+=delegate{timer.Dispose();};
        Shown+=async delegate{
            try{
                message.Text="Opening Jio…";
                string path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Linkglass","JioWeb");
                var env=await CoreWebView2Environment.CreateAsync(null,path);
                await site.EnsureCoreWebView2Async(env);
                var web=site.CoreWebView2;
                web.Settings.IsWebMessageEnabled=false;
                web.Settings.AreHostObjectsAllowed=false;
                web.Settings.IsPasswordAutosaveEnabled=false;
                web.Settings.IsGeneralAutofillEnabled=false;
                web.Settings.AreDevToolsEnabled=false;
                web.NewWindowRequested+=(s,e)=>e.Handled=true;
                web.PermissionRequested+=(s,e)=>e.State=CoreWebView2PermissionState.Deny;
                web.DownloadStarting+=(s,e)=>e.Cancel=true;
                web.NavigationStarting+=(s,e)=>{
                    if(!Allowed(e.Uri)){e.Cancel=true;ResetTimer();message.Text="Outside Jio.com. Navigation blocked.";return;}
                    loading=true;
                    if(e.Uri!=pinned)ResetTimer();
                    message.Text="Opening "+new Uri(e.Uri).GetLeftPart(UriPartial.Authority);
                };
                web.SourceChanged+=(s,e)=>{
                    if(web.Source!=pinned)ResetTimer();
                    automatic.Enabled=AccountView(web.Source);
                };
                web.NavigationCompleted+=(s,e)=>{
                    loading=false;
                    if(!e.IsSuccess || !Allowed(web.Source)){
                        ResetTimer();message.Text="Page unavailable. "+e.WebErrorStatus;return;
                    }
                    automatic.Enabled=AccountView(web.Source);
                    message.Text=new Uri(web.Source).GetLeftPart(UriPartial.Authority)+"   /   Loaded "+DateTime.Now.ToString("HH:mm:ss");
                };
                forget.Enabled=home.Enabled=true;
                web.Navigate(StartPage);
            }catch(Exception){message.Text="WebView2 unavailable. Check runtime and free disk space.";}
        };
    }
    [STAThread] static int Main(string[] args){
        if(args.Length==1 && args[0]=="--test"){
            return Allowed(StartPage) && AccountView("https://www.jio.com/selfcare/usage/") &&
              !AccountView(StartPage) && !Allowed("https://www.jio.com.invalid/") &&
              !Allowed("http://www.jio.com/") && !Allowed("https://www.jio.com@other.example/") ? 0:1;
        }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new JioWindow());
        return 0;
    }
}
