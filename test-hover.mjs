import assert from 'node:assert/strict'
import {makeHover,physicalHit,withDeadline} from './hover.js'

let next, now=0
const events=[]
const mouse=makeHover(v=>events.push(v), (fn,delay)=>next={fn, at:now+delay}, () => next=undefined)
function advance(to){
  now=to
  if(next?.at<=to){const {fn}=next;next=undefined;fn()}
}
const bounds={left:300,right:460,top:12,bottom:56}
const hit=(pos, dpi=1)=>physicalHit(pos,bounds,dpi)
const inside=()=>mouse.sync(hit({x:516,y:30},1.5),true)
const outside=()=>mouse.sync(hit({x:50,y:30}),true)

assert.equal(hit({x:516,y:30},1.5), true)
assert.equal(hit({x:200,y:15},1), false)
assert.equal(hit({x:460,y:20}), false)
assert.equal(hit(null), null)

// Idling for hours cannot consume an enter event: native samples open the preview.
advance(3_600_000)
outside()
inside()
advance(3_600_300)
inside()
assert.deepEqual(events,[])
advance(3_600_360)
assert.deepEqual(events,[true])

// A missed leave followed by re-entry must not close an expanded preview.
outside()
advance(3_600_400)
inside()
advance(3_600_600)
assert.deepEqual(events,[true])
outside()
advance(3_600_830)
assert.deepEqual(events,[true,false])

// Pausing, starting a drag, or hiding the native host invalidates pending hover.
inside()
mouse.sync(true,false)
advance(3_601_300)
assert.deepEqual(events,[true,false])
inside()
mouse.reset()
advance(3_601_700)
assert.deepEqual(events,[true,false])
inside()
advance(3_602_060)
assert.deepEqual(events,[true,false,true])
mouse.reset()
assert.deepEqual(events,[true,false,true,false])
console.log('hover: bounds, DPI, preview after long idle, pending transition cancellation')

assert.equal(await withDeadline(Promise.resolve('ready'),100),'ready')
await assert.rejects(withDeadline(new Promise(()=>{}),10),/Pointer IPC timeout/)
