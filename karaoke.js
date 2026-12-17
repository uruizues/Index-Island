const timecode = /(\d+):(\d{1,2}(?:[.:]\d+)?)/;
function seconds(value) {
 const m = value.match(timecode)
 return Number(m[1]) * 60 + Number(m[2].replace(':', '.'))
}
export function parseLrc(raw) {
 const rows = String(raw ?? '').split(/\r?\n/)
 const offsetTag = rows.map(row => row.match(/\[offset\s*:\s*([+-]?\d+)\]/i)).find(Boolean)
 const offset = offsetTag ? Number(offsetTag[1]) / 1000 : 0
 return rows.flatMap(row => {
  const starts = [...row.matchAll(/\[(\d+:\d{1,2}(?:[.:]\d+)?)\]/g)].map(m => seconds(m[1]))
  const line = row.replace(/\[[^\]]*\]/g, '')
  const tags = [...line.matchAll(/<(\d+:\d{1,2}(?:[.:]\d+)?)>/g)]
  const text = line.replace(/<\d+:\d{1,2}(?:[.:]\d+)?>/g, '')
  if (!starts.length) return []
  return starts.map(at => {
   const shift = at - starts[0] + offset
   const words = []
   let end
   if (tags.length) {
    if (tags[0].index > 0) words.push({text:line.slice(0,tags[0].index), at:at + offset})
    tags.forEach((tag, i) => {
     const part = line.slice(tag.index + tag[0].length, tags[i+1]?.index ?? line.length)
     if (part) words.push({text:part, at:seconds(tag[1]) + shift})
     else if (i===tags.length-1) end=seconds(tag[1])+shift
    })
    if (words.some((w,i) => i>0 && w.at<words[i-1].at)) words.length=0
   }
   return {at:Math.max(0,at+offset), text, words, end}
  })
 }).sort((a,b)=>a.at-b.at)
}

const vowels=/[aeiouyàáâäèéêëìíîïòóôöùúûüаеёиоуыэюя]/iu
const consonant=/\p{L}/u
const russian=/[а-яё]/iu
function splitWord(word) {
 const chars=Array.from(word)
 const nuclei=[]
 for(let i=0;i<chars.length;i++) if(vowels.test(chars[i]) && (russian.test(word)||i===0||!vowels.test(chars[i-1])))nuclei.push(i)
 const chunks=[]
 let from=0
 for(let i=1;i<nuclei.length;i++){
  const cur=nuclei[i], prev=nuclei[i-1]
  const cut=cur>prev+1&&consonant.test(chars[cur-1])&&!/[ъь]/iu.test(chars[cur-1])?cur-1:cur
  chunks.push(chars.slice(from,cut).join(''));from=cut
 }
 chunks.push(chars.slice(from).join(''))
 return chunks
}
export function karaokeParts(row, nextAt, duration) {
 if(!row?.text.trim())return []
 const finish=row.end>row.at?row.end:nextAt>row.at?nextAt:Math.max(row.at+.25, Math.min(duration||Infinity,row.at+4))
 const words=row.words?.length?row.words:[{text:row.text,at:row.at}]
 return words.flatMap((word,i)=>{
  const at=Math.min(finish,Math.max(row.at,word.at))
  const until=Math.max(at,Math.min(finish,words[i+1]?.at??finish))
  const pieces=(word.text.match(/\s+|\S+/gu)||[]).flatMap(part=>part.trim()?splitWord(part):[part])
  const weight=p=>p.trim()?Math.max(1,Array.from(p).length):0
  const total=pieces.reduce((sum,p)=>sum+weight(p),0)||1
  let used=0
  return pieces.map(text=>{
   const begin=at+(until-at)*used/total
   used+=weight(text)
   return {text,at:begin,end:at+(until-at)*used/total}
  })
 })
}
export const syllableFill=(part,time)=>Math.max(0,Math.min(1,(time-part.at)/Math.max(.05,part.end-part.at)))
