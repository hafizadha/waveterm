const vm=require('node:vm'), fs=require('node:fs'),assert=require('node:assert/strict')
const calls=[],events=[],snapshots=[],listeners={}, commands=['pause','play','next','previous','seek','volume'].map(op=>({op,value:op==='volume'?64:12345}))
let done
const finished=new Promise(resolve=>done=resolve)
const env={document:{querySelector(){return {}},createElement(){return {}},head:{append(){}}},sessionStorage:{},location:{hash:'#key'},history:{replaceState(){}},window:{addEventListener(){}},setInterval(){},AbortSignal,setTimeout,Spotify:{Player:class{
 addListener(k,v){listeners[k]=v}
 async connect(){listeners.ready({device_id:'dev'});return true}
 pause(){calls.push('pause')} resume(){calls.push('resume')} previousTrack(){calls.push('back')} nextTrack(){calls.push('skip')} setVolume(v){calls.push(v)} seek(v){calls.push(v)}
}},async fetch(path,req){
 if(path==='/state')snapshots.push(JSON.parse(req.headers['X-Event']))
 if(path==='/event')events.push(req.headers['X-Event'])
 if(path==='/controls'&&!commands.length){done();return {ok:false}}
 return {ok:true,json:()=>commands.shift()}
}}
vm.runInNewContext(fs.readFileSync('src/audio.js','utf8'),env)
env.window.onSpotifyWebPlaybackSDKReady()
listeners.player_state_changed({
 paused:false,position:1200,track_window:{current_track:{uri:'spotify:track:sample',name:'夜 café 🎶',duration_ms:60000}}
})
listeners.player_state_changed({
 paused:true,position:4000,track_window:{current_track:{uri:'spotify:track:sample',name:'夜 café 🎶',duration_ms:60000}}
})
finished.then(()=>{
 assert.ok(snapshots[1].sequence>snapshots[0].sequence)
 assert.deepEqual(snapshots.map(s=>[s.device,s.position,s.playing,s.item.name]),[
  ['dev',1200,true,'夜 café 🎶'],['dev',4000,false,'夜 café 🎶']
 ])
assert.deepEqual(calls,['pause','resume','skip','back',12345,.64]);assert.equal(events.filter(x=>x.startsWith('done:dev:')).length,6);console.log('Passed all six browser SDK commands and acknowledgements.')})
