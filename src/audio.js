'use strict';
const key = location.hash.slice(1) || sessionStorage.wave;
history.replaceState(null, '', '/');
sessionStorage.wave = key;
const statusLine = document.querySelector('#status'), button = document.querySelector('#start');
const send = (path, event='') => fetch('/'+path, {method:'POST',headers:{'X-WaveTerm':key,'X-Event':event},keepalive:true,signal:AbortSignal.timeout(5500)});
const report = event => send('event',event).catch(()=>{});
let stateSequence=Date.now()*1000, latestStateRequest=0;
function publishState(state,device=id){
  if(!device || device!==id || !enabled || failed || ended)return;
  const track=state?.track_window?.current_track;
  const clip=(text,length)=>typeof text==='string' ? text.slice(0,length).replace(/[\uD800-\uDBFF]$/,'') : '';
  const item=track ? {
    uri:clip(track.uri,160), name:clip(track.name,160), duration_ms:track.duration_ms,
    type:track.type, artists:track.artists?.slice(0,4).map(artist=>({name:clip(artist.name,80)})),
    album:{name:clip(track.album?.name,120)}
  } : null;
  const snapshot=JSON.stringify({
    device, sequence:++stateSequence, item, position:state?.position,
    playing:state?.paused===false, shuffle:state?.shuffle, repeat:state?.repeat_mode
  }).replace(/[^\x20-\x7e]/g,ch=>'\\u'+ch.charCodeAt(0).toString(16).padStart(4,'0'));
  send('state',snapshot).catch(()=>{});
}
async function sampleState(){
  if(!id || !enabled || failed || ended || typeof player.getCurrentState!=='function')return;
  const device=id, request=++latestStateRequest;
  try {
    const state=await player.getCurrentState();
    if(request===latestStateRequest)publishState(state,device);
  }catch{}
}
setInterval(sampleState,2000);
let player, id='', enabled=true, failed=false;
function fail(message){
  failed=true; button.hidden=false;
  statusLine.textContent=message;
  button.disabled=false;
  button.textContent='[ Retry ]';
  report('error:'+message.replace(/[^ -~]/g,' ').slice(0,145));
}
async function access(cb){
  try{
    for(let n=0;n<40;n++){
      const r=await send('access');
      if(!r.ok)break;
      const t=await r.json();
      if(t.access){cb(t.access);return}
      await new Promise(resolve=>setTimeout(resolve,500));
    }
  }catch{}
  fail('Reopen audio from WaveTerm with D, or sign in again.');
}
function ready(){
  if(!id || failed)return;
  if(!enabled){statusLine.textContent='Click Enable audio to use this computer.';return}
  statusLine.textContent='Ready. Choose a song in the WaveTerm desktop window.';
  button.hidden=true;
  report('ready:'+id).then(sampleState);
}
button.onclick=async()=>{
  if(failed){location.reload();return}
  try{
    await player.activateElement();
    enabled=true;
    statusLine.textContent='Waiting for Spotify to register WaveTerm...';
    ready();
  }catch{fail('Allow autoplay in Firefox, then retry.')}
};
window.onSpotifyWebPlaybackSDKReady=()=>{
  player=new Spotify.Player({name:'WaveTerm',getOAuthToken:access,volume:0.65});
  player.addListener('ready',e=>{if(id!==e.device_id){id=e.device_id;controlLoop(id)}ready()});
  player.addListener('not_ready',()=>{report('offline:'+id);id='';fail('Spotify disconnected. Retry to reconnect.')});
  player.addListener('autoplay_failed',()=>{enabled=false;button.hidden=false;statusLine.textContent='Click Enable audio, then press Play again in WaveTerm.';report('blocked')});
  for(const type of ['initialization_error','authentication_error','account_error','playback_error']){
    player.addListener(type,e=>{button.hidden=false;fail(e.message || type)});
  }
  player.addListener('player_state_changed',state=>{latestStateRequest++;publishState(state)});
  button.disabled=false;
  statusLine.textContent='Starting Spotify audio...';
  player.connect().then(ok=>{if(!ok)fail('Connection failed. Check protected media settings and retry.')}).catch(()=>fail('Spotify connection failed.'));
};
const sdk=document.createElement('script');
sdk.src='https://sdk.scdn.co/spotify-player.js';
sdk.onerror=()=>fail('Spotify SDK unavailable. Check your connection and retry.');
document.head.append(sdk);
window.addEventListener('pagehide',()=>{if(id)report('offline:'+id);player?.disconnect()});
let ended=false;
async function checkSession(){
  if(ended)return;
  try{if((await send('event','ping')).ok)return}catch{}
  if(ended)return;
  ended=true;
  id='';
  player?.disconnect();button.hidden=true;
  statusLine.textContent='Desktop session ended. You can close this tab.';
  window.close();
}
setInterval(checkSession,12000);

// Long-poll the local desktop process. Only the addressed SDK instance receives
// a command. Execute commands serially, even for rapid keyboard input.
async function controlLoop(device){
  while (device && id===device && !failed) {
    let cmd;
    try {
      const result=await send('controls', device);
      if(!result.ok)return;
      cmd=await result.json();
    } catch {
      await checkSession();
      if(ended)return;
      await new Promise(resolve=>setTimeout(resolve,600));
      continue;
    }
    if(!cmd || id!==device)continue;
    try {
      switch (cmd.op) {
        case 'play': await player.resume();break;
        case 'pause': await player.pause();break;
        case 'next': await player.nextTrack();break;
        case 'previous': await player.previousTrack();break;
        case 'seek': await player.seek(cmd.value);break;
        case 'volume': await player.setVolume(cmd.value/100);break;
        default: continue;
      }
      await report('done:'+device+':'+cmd.op+(cmd.op==='volume'?':'+cmd.value:''));
      void sampleState();
    } catch(err) {
      await report('error:Spotify '+cmd.op+': '+String(err.message||'Playback unavailable').replace(/[^ -~]/g,' ').slice(0,110));
    }
  }
}
