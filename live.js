import {invoke} from '@tauri-apps/api/core'
import {parseLrc} from './karaoke.js'
export {parseLrc} from './karaoke.js'
const cache=new Map()
export async function getLyrics(s){
 if(!s.spotify)return []
 if(cache.has(s.key))return cache.get(s.key)
 const raw=await invoke('synced',{source:s.source,title:s.title,artist:s.artist,album:s.album,duration:Math.round(s.duration)})
 const lrc=parseLrc(raw)
 if(cache.size>=80)cache.delete(cache.keys().next().value)
 cache.set(s.key,lrc)
 return lrc
}
export const weatherTheme=5 // Keep stored weather preferences stable.
export const themes=[
 ['Index','Inter Variable','#ffb18d','✦'],['Весна','Manrope','#bce9bf','❀'],['Лето','Inter Variable','#ffcc66','☀'],['Осень','Manrope','#ffab65','❧'],['Зима','Manrope','#a8e7ff','❄'],
 ['По погоде','Manrope','#a8e7ff','☁'],
 ['Угли','Segoe UI','#efb768','✦'],
 ['Атлас','Segoe UI','#eee3bc','✧'],
 ['Резонанс','Inter Variable','#d6a0ff','◎'],
 ['Призма','Manrope','#ff97a8','◈'],
 ['Радар','Segoe UI','#8ee5cf','⌖'],
 ['Чёрная дыра','Manrope','#ffc791','◉'],
]
export const compact=n=>n==null?'—':Intl.NumberFormat('en',{notation:'compact',maximumFractionDigits:2}).format(n)
export const number=n=>n==null?'—':n.toLocaleString('ru')
export function accent(src,apply){
 const image=new Image()
 image.onload=()=>{
 const ctx=document.createElement('canvas').getContext('2d')
 ctx.drawImage(image,0,0,16,16)
 const pixels=ctx.getImageData(0,0,16,16).data
 let score=0,color=''
 for(let i=0;i<pixels.length;i+=4){
 const rgb=Array.from(pixels.slice(i,i+3)),hi=Math.max(...rgb),s=hi-Math.min(...rgb)
 if(s>score){score=s;color='rgb('+rgb.map(x=>Math.round(x/hi*155+100)).join(',')+')'}
 }
 if(score>15)apply(color)
 }
 image.src=src
}
