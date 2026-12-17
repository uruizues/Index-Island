// Feed both browser pointer events and Windows physical hit-test samples here.
// WebView2 can miss pointerenter when its transparent host starts click-through.
export function makeHover(change, schedule = setTimeout, cancel = clearTimeout) {
  let timer, pending, shown = false
  function stop() {
    if (pending !== undefined) cancel(timer)
    pending = undefined
  }
  return {
    sync(inside, eligible) {
      if (!eligible) {
        this.reset()
        return
      }
      if (inside === shown) {
        stop()
        return
      }
      if (pending === inside) return
      stop()
      pending = inside
      timer = schedule(() => {
        pending = undefined
        shown = inside
        change(shown)
      }, inside ? 360 : 230)
    },
    reset() {
      stop()
      if (shown) {
        shown = false
        change(false)
      }
    },
  }
}

export function physicalHit(pos, rect, scale) {
  if (!pos || !rect || !Number.isFinite(scale) || scale <= 0) return null
  const x = pos.x / scale, y = pos.y / scale
  return x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

// Win32 or WebView requests can stall during lock/resume. Do not deadlock polling.
export function withDeadline(operation, timeout=500) {
  let timer
  return Promise.race([
    operation,
    new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error('Pointer IPC timeout')),timeout)})
  ]).finally(()=>clearTimeout(timer))
}
