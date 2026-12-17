export const MEDIA_IDLE_MS=60_000
export function mediaActivity(previous, observed, now) {
 if(observed==='playing')return {idle:false, since:null, missing:0}
 const missing=observed==='missing'?(previous?.missing||0)+1:0
 if(!previous||previous.idle)return {idle:true,since:null,missing}
 // A transient WinRT read failure should neither clear metadata nor start the timer.
 if(observed==='missing'&&missing<3)return {...previous,missing}
 const since=previous.since??now
 return {idle:now-since>=MEDIA_IDLE_MS,since,missing}
}
export function advanceMediaIdle(state,now) {
 return state&&!state.idle&&state.since!==null&&now-state.since>=MEDIA_IDLE_MS
  ? {...state,idle:true,since:null}:state
}
