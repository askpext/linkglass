// This isolated function runs only in the selected document. Keep all parsing
// here so page text, form fields and account identifiers stay in the tab.
export function collect(kind, previous) {
  const {hostname, protocol, pathname, origin} = location;
  const usage = kind==="usage";
  const allowed = usage
    ? ["https://www.jio.com","https://jio.com"].includes(origin)
    : /^https?:$/.test(protocol) && /^(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.)\d/.test(hostname) && /^\d+(\.\d+){3}$/.test(hostname);
  if (!allowed || (previous && (previous.origin!==origin || previous.pathname!==pathname)))
    return {error:"Open the original Jio.com or private gateway dashboard."};
  if ([...document.querySelectorAll('input[type=password],input[autocomplete=one-time-code]')].some(e=>e.getClientRects().length))
    return {error:"Finish signing in before pairing."};
  let root;
  if (previous) root=document.querySelector(previous.selector);
  else {
    const selection=window.getSelection();
    if (selection?.rangeCount && !selection.isCollapsed){
      root=selection.getRangeAt(0).commonAncestorContainer;
      if(root.nodeType!==1) root=root.parentElement;
      if(!usage) root=root.closest("table,[role=grid],[role=table]") || root;
    }
    if(!root && !usage){
      const tables=[...document.querySelectorAll("table")].filter(t=>/ip address|mac address/i.test(t.innerText) && t.getClientRects().length);
      if(tables.length===1) root=tables[0];
    }
  }
  if(!root || !root.getClientRects().length || root===document.body || root===document.documentElement)
    return {error:"Highlight only the summary or full table, then pair again."};
  const parts=[];
  for(let e=root;e && e!==document.documentElement;e=e.parentElement)
    parts.unshift(e.localName+":nth-child("+([...e.parentElement.children].indexOf(e)+1)+")");
  const config={selector:"html > "+parts.join(" > "),origin,pathname};
  const rows=[];
  if(usage){
    const text=root.innerText.replace(/\s+/g," ").trim();
    if(text.length>600 || !/\b(used|usage|available|remaining|left|balance|consumed|quota|of)\b/i.test(text))
      return {error:"Highlight usage including its Used or Remaining label."};
    const values=[...text.matchAll(/\b\d[\d,]*(?:\.\d+)?\s*(?:KB|MB|GB|TB)\b(?!\s*\/\s*s)/gi)];
    if(!values.length || values.length>3) return {error:"Select a summary with 1–3 data amounts."};
    // Keep the provider's labels and order, including 'X of Y remaining'.
    const tokens=text.match(/\b(?:used|usage|available|remaining|left|balance|consumed|quota|of|data|total|out|from|daily|monthly|plan|today|high|speed|per|day)\b|\b\d[\d,]*(?:\.\d+)?\s*(?:KB|MB|GB|TB)\b(?!\s*\/\s*s)/gi);
    if(tokens.join(" ").length>70) return {error:"Select only the data allowance summary."};
    rows.push(tokens.join(" "));
  } else {
    const container=root.closest("table")?.parentElement || root.parentElement;
    const expected=container?.innerText.match(/\b(?:of\s+(\d+)\s+(?:entries|devices)|connected (?:devices|clients)\s*[:(]?\s*(\d+))/i);
    const count=expected ? Number(expected[1]??expected[2]) : null;
    const tableRows=[...root.querySelectorAll("tr,[role=row]")].filter(r=>r.getClientRects().length && !r.closest("thead") && !r.querySelector("th,[role=columnheader]"));
    const lines=tableRows.length?tableRows.map(r=>r.innerText.replace(/\s+/g," ").trim()):root.innerText.split("\n");
    for(const line of lines){
      const ip=line.match(/\b(?:\d{1,3}\.){3}\d{1,3}\b/)?.[0];
      const mac=line.match(/\b(?:[a-f\d]{2}[:-]){5}[a-f\d]{2}\b/i)?.[0];
      if(!ip && !mac){
        if(tableRows.length && count!==0) return {error:"Unrecognized row. Select only connected devices."};
        continue;
      }
      const name=line.replace(ip||"","").replace(mac||"","").trim().split(/\s+/).filter(w=>!/^\d+$/.test(w)).slice(0,3).join(" ").slice(0,24);
      rows.push([name,ip,mac].filter(Boolean).join(" "));
    }
    if((!rows.length && count!==0) || (count!==null && count!==rows.length) || /\boffline\b|\bdisconnected\b/i.test(root.innerText))
      return {error:"Select connected clients only and show all rows."};
  }
  return {config,message:{kind,source:hostname,rows,count:rows.length}};
}
