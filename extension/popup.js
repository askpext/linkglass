const statusLine = document.querySelector("#result");
async function refresh(){
  const state = await chrome.storage.session.get(null);
  for(const kind of ["devices","usage"]){
    document.getElementById(kind+"Status").textContent = state[kind]?.status || "Not paired";
  }
}
for(const button of document.querySelectorAll("button")){
  button.onclick = async () => {
    statusLine.textContent="Connecting…";
    const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
    const result=await chrome.runtime.sendMessage({kind:button.id,id:tab.id});
    statusLine.textContent=result;
    await refresh();
  };
}
chrome.storage.onChanged.addListener(refresh);
refresh();
