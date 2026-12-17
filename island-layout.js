// Use only rendered content. Off-screen tracks/verses never affect capsule size.
export function fitIslandWidths({availableWidth,idle,title,artist,current,next,note,temp,clock,native},measure) {
 const cap=n=>Math.min(Math.max(1,availableWidth),Math.ceil(n))
 const text=(value,size,weight,font)=>measure(value||'',size,weight,font)
 const weather=text(temp,12,400,'mini')+text(clock,12,570,'mini')
 const compact=idle?Math.max(93,56+weather):Math.max(152,
   137+weather+text(current||title,13,600,'mini'))
 const preview=Math.max(200,compact,191+weather+Math.max(text(title,13,570,'mini'),text(artist,12,400,'mini')),
   44+Math.max(text(current,13,600,'mini'),text(next,13,400,'mini')))
 const detail=Math.max(native?270:214,
   146+Math.max(text(title,20,650,'heading'),text(artist,12,400,'island')),
   39+Math.max(text(current,17,600,'island'),text(next,14,400,'island'),text(note,14,400,'island')))
 return {compact:cap(compact),preview:cap(preview),detail:cap(detail)}
}
