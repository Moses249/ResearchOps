/* Secrets stay out of browser storage. Server persistence is explicit and encrypted. */
(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  let locale='ko', csrf='', selected=null, timer=null, config={}, storageConfig={}, current=null, reports=[], opened=null, pendingProfile=null, localWorkspaceId=null;
  let dbBusy=false, dbFeedback={phase:'idle'};
  const t = key => window.jobMessages[locale][key] || window.jobMessages[locale]['generic-error'];
  function el(tag,text,cls) { const e=document.createElement(tag); if(text!==undefined)e.textContent=text; if(cls)e.className=cls; return e; }
  function settings() { $('db-backend').value=storageConfig.selected_backend||'supabase';$('connection-dialog').showModal(); $('close-settings').focus(); }
  function configured() { if(!config.profile || !config.database?.tested) { settings(); return false; } return true; }
  function fail(e,target='error') { $(target).textContent=t(e.message); }
  async function api(path,body,method='POST',signal) {
    const options=body===undefined?{}:{method,headers:{'Content-Type':'application/json','X-ResearchOps-CSRF':csrf},body:JSON.stringify(body)};
    if(signal)options.signal=signal;
    const response=await fetch(path,options); let value;
    try { value=await response.json(); } catch { throw Error('generic-error'); }
    if(!response.ok)throw Error(value.code||'generic-error'); return value;
  }
  function primary() {
    const button=$('start');
    if(current?.session?.status==='running') { button.textContent=t('view-progress'); button.onclick=()=>$('current').scrollIntoView({behavior:'smooth'}); }
    else if(reports.length) { button.textContent=t(reports[0].gates?.ready?'open-report':'open-draft'); button.onclick=()=>openReport(reports[0]); }
    else if(current && current.status!=='COMPLETE') { button.textContent=t('resume'); button.onclick=()=>execute(current.id); }
    else { button.textContent=t('start'); button.onclick=startNew; }
  }
  function translate() {
    document.documentElement.lang=locale;
    document.querySelectorAll('[data-i18n]').forEach(e=>e.textContent=t(e.dataset.i18n));
    $('locale').textContent=locale==='ko'?'EN':'한국어';
    $('connection-hint').textContent=config.database?.tested?'':t('needs-setup'); modelFields(); renderDbFeedback(); renderStorage(); primary();
  }
  function renderDbFeedback() {
    const phase=dbFeedback.phase;
    const feedback=$('db-feedback');
    feedback.dataset.state=phase==='error'||phase==='timeout'?'error':phase==='success'?'success':phase;
    feedback.setAttribute('role',phase==='error'||phase==='timeout'?'alert':'status');
    if(phase==='error')feedback.textContent=t('db-test-failed')+' '+t(dbFeedback.code)+' '+t('db-retry-note');
    else feedback.textContent=t(phase==='checking'?'db-test-checking':phase==='success'?'db-test-success':phase==='timeout'?'db-test-timeout':phase==='changed'?'db-test-changed':config.database?.tested?'db-test-verified':config.database?.configured?'db-test-unverified':'db-test-empty');
    $('db-submit').textContent=t(dbBusy?'db-test-busy':'save-test');
    $('db-form').setAttribute('aria-busy',String(dbBusy));
    renderCapabilities();
  }
  function renderCapabilities() {
    const dbState={checking:'db-test-busy',error:'db-last-failed',timeout:'db-outcome-unknown',changed:'db-draft-unverified'}[dbFeedback.phase];
    $('capabilities').textContent=['database','search','model','mail'].map(k=>t(k)+': '+t(k==='database'&&dbState?dbState:config[k]?.tested?'connection-tested':config[k]?.configured?'configured':'missing')).join(' · ')+' · '+t(config.operations_enabled?'operational':'read-only');
  }
  $('db-form').oninput=()=>{if(!dbBusy){dbFeedback={phase:'changed'};renderDbFeedback();}};
  const modelDrafts={};
  let modelDirty=false;
  $('model-form').oninput=()=>{modelDirty=true;modelFields();};
  function modelFields() {
    const codex=$('model-provider').value==='codex';
    $('codex-note').hidden=!codex;
    $('model-key-label').textContent=codex?t('bridge-code'):'API key';
    $('model-state').textContent=modelDirty?t('model-unsaved'):config.model?.tested?t('connection-tested'):config.model?.configured?t('configured'):t('missing');
    $('model-test').disabled=modelDirty||!config.model?.configured;
  }
  $('model-provider').onchange=()=>{
    modelDirty=true;
    const kind=$('model-provider').value, old=kind==='codex'?'api':'codex';
    modelDrafts[old]={url:$('model-url').value,r:$('research-model').value,v:$('verify-model').value};
    const draft=modelDrafts[kind]||(kind==='codex'?{url:'http://host.docker.internal:8791/v1',r:'gpt-6-luna',v:'gpt-6-luna'}:{url:'https://api.openai.com/v1',r:'',v:''});
    $('model-url').value=draft.url;$('research-model').value=draft.r;$('verify-model').value=draft.v;$('model-key').value='';modelFields();
  };
  async function refreshConfig(signal) {
    config=await api('/api/job-research/connections',undefined,'GET',signal); csrf=config.csrf;
    storageConfig=await api('/api/settings/storage',undefined,'GET',signal);
    translate();
  }
  async function loadRuns() {
    const runs=await api('/api/job-research/runs'); $('history').replaceChildren(); $('new-run').hidden=!runs.length;
    if(!runs.length) $('history').append(el('p',t('empty'),'muted'));
    for(const run of runs) {
      const row=el('div',undefined,'row'), info=el('div');
      info.append(el('strong',t(run.role==='weekly'?'weekly':'daily')),el('small',run.report_as_of+' · '+t(run.session?.status==='running'?'running':run.status==='COMPLETE'?'complete':'partial')));
      const open=el('button',t('open'),'btn'); open.onclick=()=>showRun(run.id).catch(fail); row.append(info,open); $('history').append(row);
    }
    return runs;
  }
  async function showRun(id) {
    if(selected!==id) { $('reader').hidden=true; opened=null; }
    selected=id; clearTimeout(timer); const run=await api('/api/job-research/runs/'+encodeURIComponent(id));
    if(selected!==id)return; current=run; const busy=run.session?.status==='running';
    $('current').hidden=false; $('run-summary').replaceChildren(el('span',t(busy?'running':run.status==='COMPLETE'?'complete':'partial'),'badge'));
    const diagnostic=run.session?.diagnostic;
    if(diagnostic) { const key=window.jobMessages[locale][diagnostic.error]?diagnostic.error:diagnostic.code; $('run-summary').append(el('p',t(key))); }
    $('diagnostic').textContent=diagnostic?JSON.stringify(diagnostic,null,2):(run.session?.stage||'');
    if(run.status!=='COMPLETE') { const resume=el('button',t('resume'),'btn'); resume.disabled=busy; resume.onclick=()=>execute(id); $('run-summary').append(resume); }
    const actual=await api('/api/job-research/runs/'+encodeURIComponent(id)+'/reports'); if(selected!==id)return; reports=actual;
    $('report-links').replaceChildren();
    for(const report of reports) { const open=el('button',t(report.gates?.ready?'open-report':'open-draft'),'btn'); open.onclick=()=>openReport(report); $('report-links').append(open); }
    if(opened) { const latest=reports.find(r=>r.id===opened.id); if(latest) { opened={...latest,delivery_status:opened.delivery_status}; readerStatus(); } }
    primary();
    if(busy)timer=setTimeout(()=>{ if(selected===id)showRun(id).then(loadRuns).catch(fail); },1500);
  }
  function readerStatus() {
    if(!opened)return;
    $('report-freshness').textContent=opened.stale?t('stale-report'):opened.freshness==='unverified'?t('freshness-unverified'):'';
    $('deliver-report').hidden=!opened.gates?.ready;
    const reconcile=['sending','sent_unconfirmed','failed'].includes(opened.delivery_status);
    $('deliver-report').disabled=opened.delivery_status==='verified'||(!reconcile&&(opened.stale||opened.freshness!=='verified'));
    $('report-gaps').replaceChildren();
    const labels={full_assessment_readback:'improve-assessment',official_market_sources:'improve-market',priority_and_linkedin_checks:'improve-priority',database_manifest_validation:'improve-report'};
    for(const gap of opened.gates?.missing||[]) if(labels[gap]) { const button=el('button',t(labels[gap]),'btn'); button.onclick=()=>improve(opened.id,gap); $('report-gaps').append(button); }
  }
  async function openReport(report) {
    opened=report; $('reader').hidden=false; $('report-frame').src='/api/job-research/reports/'+encodeURIComponent(report.id); $('delivery-status').textContent='';
    readerStatus(); $('reader').scrollIntoView({behavior:'smooth'}); $('deliver-report').onclick=()=>sendReport(report.id);
    try { const deliveries=await api('/api/job-research/reports/'+encodeURIComponent(report.id)+'/delivery'); const status=deliveries[0]?.status;
      if(opened?.id!==report.id)return;
      opened.delivery_status=status||null; readerStatus();
      if(status) { $('delivery-status').textContent=t(status==='verified'?'delivery-verified':'delivery-pending'); $('deliver-report').textContent=t(status==='verified'?'delivery-verified':status==='prepared'?'send-report':'verify-delivery'); }
      else { $('deliver-report').textContent=t('send-report'); }
    } catch(e) { fail(e); }
  }
  async function execute(id) {
    if(!configured())return;
    try { $('error').textContent=''; await api('/api/job-research/runs/'+encodeURIComponent(id)+'/execute',{}); await showRun(id); await loadRuns(); } catch(e) { fail(e); }
  }
  async function startNew() {
    if(!configured())return;
    try { $('start').disabled=true; const run=await api('/api/job-research/runs',{role:$('role').value}); await execute(run.id); } catch(e) { fail(e); } finally { $('start').disabled=false; }
  }
  async function improve(artifact,gap) {
    if(!configured() || !selected)return;
    try { const next=await api('/api/job-research/runs/'+encodeURIComponent(selected)+'/improvements',{artifact_id:artifact,gap}); await execute(next.id); } catch(e) { fail(e); }
  }
  async function sendReport(id) {
    $('deliver-report').disabled=true;
    try { const result=await api('/api/job-research/reports/'+encodeURIComponent(id)+'/deliver',{}); if(opened?.id===id) { $('delivery-status').textContent=t(result.status==='verified'?'delivery-verified':'delivery-pending'); if(selected)await showRun(selected); if(opened?.id===id)await openReport(opened); } await loadRuns(); } catch(e) { fail(e); } finally { if(opened?.id===id)readerStatus(); }
  }
  async function save(path,body) {
    $('settings-error').textContent='';
    try { await api(path,body,'PUT'); await refreshConfig(); $('message').textContent=t('saved'); return true; } catch(e) { fail(e,'settings-error'); return false; }
  }
  $('settings').onclick=settings; $('close-settings').onclick=()=>{ $('db-url').value='';$('connection-dialog').close(); $('settings').focus(); };
  $('new-run').onclick=startNew;
  $('role').onchange=()=>{ clearTimeout(timer); selected=null; current=null; reports=[]; opened=null; $('current').hidden=true; $('reader').hidden=true; primary(); };
  $('locale').onclick=async()=>{ locale=locale==='ko'?'en':'ko'; translate(); try { await refreshConfig(); await loadRuns(); if(selected)await showRun(selected); if(opened)readerStatus(); } catch(e) { fail(e); } };
  $('load-profile').onclick=async()=>{ try { const file=$('profile-file').files[0]; if(!file||file.size>2_000_000)throw Error('invalid_private_profile'); const profile=JSON.parse(await file.text());if(storageConfig.saved){pendingProfile=profile;$('settings-error').textContent=t('profile-staged');}else{await save('/api/job-research/connections/profile',profile);} $('profile-file').value=''; } catch { fail(Error('invalid_private_profile'),'settings-error'); } };
  function renderStorage() {
    $('storage-status').textContent=t(storageConfig.restore_failed?'storage-failed':storageConfig.restored?'storage-restored':storageConfig.saved?'storage-saved':'storage-session')+' · '+(storageConfig.selected_backend==='local'?t('local-postgres'):'Supabase');
    $('storage-restore').disabled=!storageConfig.bootstrap_present;
    $('storage-forget').disabled=!storageConfig.saved;
    $('storage-enable').disabled=!config.profile||!config.database?.configured;
    const picker=$('workspace-picker'), previous=picker.value;
    picker.replaceChildren();
    for(const target of storageConfig.targets||[]){const option=el('option',(target.backend==='local'?t('local-postgres'):'Supabase')+' · '+target.workspace_id.slice(0,8));option.value=target.workspace_id;picker.append(option);}
    if([...picker.options].some(o=>o.value===previous))picker.value=previous;
    $('workspace-select').disabled=!picker.options.length;
  }
  $('db-backend').onchange=()=>{
    const local=$('db-backend').value==='local';
    $('backend-note').textContent=t(local?'local-setup-note':'supabase-first');
    $('db-schema').value=local?'research_archive':'';
    $('db-url').value='';
  };
  $('storage-enable').onclick=async()=>{try{await api('/api/settings/storage/initialize',{});await refreshConfig();}catch(e){fail(e,'settings-error');}};
  $('storage-restore').onclick=async()=>{try{await api('/api/settings/storage/restore',{});await refreshConfig();}catch(e){fail(e,'settings-error');}};
  $('storage-forget').onclick=async()=>{try{await api('/api/settings/storage/forget',{});await refreshConfig();}catch(e){fail(e,'settings-error');}};
  $('workspace-select').onclick=async()=>{try{const target=(storageConfig.targets||[]).find(t=>t.workspace_id===$('workspace-picker').value);if(!target)return;await api('/api/settings/storage/select',target);pendingProfile=null;await refreshConfig();$('db-backend').value=storageConfig.selected_backend;}catch(e){fail(e,'settings-error');}};
  $('model-test').onclick=async()=>{try{await api('/api/connection/test',{});await refreshConfig();}catch(e){fail(e,'settings-error');}};
  $('mail-test').onclick=async()=>{try{await api('/api/job-research/connections/mail/test',{});await refreshConfig();}catch(e){fail(e,'settings-error');}};
  $('db-form').onsubmit=async event=>{
    event.preventDefault();if(dbBusy)return;$('settings-error').textContent='';
    const backend=$('db-backend').value;
    const body={backend,url:$('db-url').value,schema:$('db-schema').value,root_certificate:$('db-cert').value||null};
    if(backend===storageConfig.selected_backend&&storageConfig.selected_workspace)body.workspace_id=storageConfig.selected_workspace;
    dbBusy=true;dbFeedback={phase:'checking'};
    $('db-form').querySelectorAll('input,select,button').forEach(control=>control.disabled=true);
    renderDbFeedback();
    const controller=new AbortController(), deadline=setTimeout(()=>controller.abort(),45000);
    const request=(path,payload,method)=>api(path,payload,method,controller.signal);
    try {
      if(backend==='local'){
        body.workspace_id=localWorkspaceId||(localWorkspaceId=crypto.randomUUID());
        if(pendingProfile)body.profile=pendingProfile;
        await request('/api/settings/storage/local/initialize',body);
        localWorkspaceId=null;pendingProfile=null;
      }else if(pendingProfile){
        await request('/api/settings/storage/connect',{profile:pendingProfile,database:body,initialize_settings:true});pendingProfile=null;
      }else{
        await request('/api/job-research/connections/database',body,'PUT');
        await request('/api/job-research/connections/database/test',{});
      }
      await refreshConfig(controller.signal);
      if(!config.database?.tested)throw Error('database_verification_unconfirmed');
      dbFeedback={phase:'success'};$('db-url').value='';
      if(!storageConfig.saved && config.database?.tested)$('storage-panel').open=true;
    }catch(e){dbFeedback=e.name==='AbortError'?{phase:'timeout'}:{phase:'error',code:e.message};}
    finally{clearTimeout(deadline);dbBusy=false;$('db-form').querySelectorAll('input,select,button').forEach(control=>control.disabled=false);renderDbFeedback();}
  };
  $('search-form').onsubmit=async event=>{ event.preventDefault(); await save('/api/job-research/connections/search',{key:$('search-key').value}); $('search-key').value=''; };
  $('model-form').onsubmit=async event=>{ event.preventDefault(); try { await api('/api/connection',{provider:$('model-provider').value,base_url:$('model-url').value,researcher_model:$('research-model').value,verifier_model:$('verify-model').value,api_key:$('model-key').value}); modelDirty=false;await refreshConfig(); } catch(e) { fail(e,'settings-error'); } $('model-key').value=''; };
  $('mail-form').onsubmit=async event=>{ event.preventDefault(); if(await save('/api/job-research/connections/mail',{client_id:$('google-client').value,client_secret:$('google-secret').value})) { try { const result=await api('/api/job-research/oauth/google/start',{}); $('google-auth').href=result.authorization_url; $('google-auth').hidden=false; } catch(e) { fail(e,'settings-error'); } } $('google-secret').value=''; };
  window.addEventListener('focus',()=>{refreshConfig().catch(()=>{});});
  (async()=>{ try { await refreshConfig(); const model=await api('/api/connection');if(model.configured){$('model-provider').value=model.provider||'api';$('model-url').value=model.base_url;$('research-model').value=model.researcher_model;$('verify-model').value=model.verifier_model;modelFields();} const runs=await loadRuns(); if(runs[0])await showRun(runs[0].id); primary(); } catch(e) { fail(e); } })();
})();
