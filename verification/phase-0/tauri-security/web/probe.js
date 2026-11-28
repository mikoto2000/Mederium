// All bridge commands exist only in this isolated, non-distributed probe.
(async()=>{
  const invoke=window.__TAURI__.core.invoke;
  const checks=[];
  checks.push((await invoke('status',{limit:1})).configured===true);
  for(const [command,args] of [
    ['status',{limit:999}],['status',{limit:'invalid'}],['read_key',{}],['forbidden',{}],['plugin:fs|read_text_file',{path:'arbitrary'}],
    ['plugin:shell|execute',{program:'arbitrary'}],['plugin:http|fetch',{url:'https://example.invalid'}]
  ]) {
    try {await invoke(command,args);checks.push(false);} catch {checks.push(true);}
  }
  document.getElementById('text').textContent='<img src=x onerror="window.injected=true">';
  checks.push(!window.injected && document.querySelectorAll('#text img').length===0);
  const violations=[];
  document.addEventListener('securitypolicyviolation',e=>violations.push(e.violatedDirective));
  try {await fetch('https://example.invalid/blocked');} catch {}
  const image=document.createElement('img');image.src='https://example.invalid/image';document.body.append(image);
  const script=document.createElement('script');script.textContent='window.injected=true';document.body.append(script);
  await new Promise(resolve=>setTimeout(resolve,300));
  checks.push(violations.some(v=>v.startsWith('connect-src')));
  checks.push(violations.some(v=>v.startsWith('img-src')) && !window.injected && violations.some(v=>v.startsWith('script-src')));
  window.location.href='https://example.invalid/navigation';
  await new Promise(resolve=>setTimeout(resolve,300));
  checks.push((await invoke('status',{limit:1})).deniedNavigations>0);
  await invoke('report',{results:checks});
})();
