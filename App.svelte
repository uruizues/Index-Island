<script>
 import NetworkTools from './NetworkTools.svelte'
 import {estimate,usd} from './pricing.js'
 import {climate} from './climate.js'
 import ThemeScene from './ThemeScene.svelte'
 import {invoke} from '@tauri-apps/api/core'
 import {listen} from '@tauri-apps/api/event'
 import {themes,weatherTheme,getLyrics,compact,number,accent} from './live.js'
 import {karaokeParts,syllableFill} from './karaoke.js'
 import {mediaActivity,advanceMediaIdle} from './media-idle.js'
 import {fitIslandWidths} from './island-layout.js'
 import {RefreshCw,LockKeyhole,ArrowUpRight,MapPin,Search,Speaker,Cpu,Terminal,CloudRain,CloudFog,CloudLightning,CloudSun,Palette} from '@lucide/svelte'
 import {onMount} from 'svelte'
 import {spring} from 'svelte/motion'
 import {isTauri} from '@tauri-apps/api/core'
 import {getCurrentWindow} from '@tauri-apps/api/window'
 import {makeHover,physicalHit,withDeadline} from './hover.js'
 import {Wifi,Bluetooth,Moon,MicOff,Sun,Volume2,VolumeX,Settings2,ChevronLeft,ChevronRight,Pause,Play,SkipBack,SkipForward,CloudSnow,Cloud,MoonStar,Wind,Droplets,Eye,Power,Music2,Headphones,AudioLines,Check} from '@lucide/svelte'
 import a from './cover0.svg'
 import b from './cover1.svg'
 import c from './cover2.svg'
 const native=isTauri(), win=native && getCurrentWindow()
 const tracks=[
 [a,'Afterglow','Mira Vale','#ffb18d',['Город медленно гаснет','На ладонях закат','Мы с тобой в невесомости','И не хочется назад','Где-то за облаками','Догорает рассвет']],
 [b,'Blue Hour','North Arcade','#96cdff',['Under neon skies','Let the waves come closer','We are satellites','Turning in the blue']],
 [c,'Лиловый дым','Эхо лета','#efb2e2',['Тихо падает свет','На пустые перроны','Мы оставили след','На стекле вагонов']]]
 let track=0, time=0, playing=!native, now=new Date(), vol=native?0:68, light=native?0:42, flags=native?[null,null,null,null]:[true,true,false,false]
 let usageEnabled=localStorage.getItem('usageEnabled')==='on'
 $: localStorage.setItem('usageEnabled',usageEnabled?'on':'off')
 let page='home', open=false, preview=false, hover=true, lyrics=!native||localStorage.getItem('lyricsEnabled')==='on', idle=native, box, drag, suppress=false, width=innerWidth,height=innerHeight
 const hoverState=makeHover(value=>preview=value)
 const eligible=()=>hover&&!open&&!idle&&!drag
 const amount=spring(0,{stiffness:.115,damping:.59,precision:.0005})
 const peek=spring(0,{stiffness:.14,damping:.63,precision:.001})
 const size=spring(160,{stiffness:.2,damping:.72})
 const previewSize=spring(256,{stiffness:.2,damping:.72})
 let previewWordsHeight=0, panelHeight=0
 const pad=n=>String(n).padStart(2,'0'), fmt=t=>Math.floor(t/60)+':'+pad(Math.floor(t%60))
 $: clock=pad(now.getHours())+':'+pad(now.getMinutes())
 let current=null, stamps=[], duration=native?0:196, spectrum=Array(7).fill(0), info={}, meteo=null, tint='#ffb18d'
 let themedIsland=localStorage.getItem('themedIsland')!=='off'
 const reducedMotion=matchMedia('(prefers-reduced-motion: reduce)')
 let followsReducedMotion=reducedMotion.matches
 let themeMotion=localStorage.getItem('themeMotion')
 $: animateTheme=themeMotion===null?!followsReducedMotion:themeMotion==='on'
 $: localStorage.setItem('themedIsland',themedIsland?'on':'off')
 $: if(themeMotion!==null)localStorage.setItem('themeMotion',themeMotion)
 const themeDisplayOrder=themes.map((_,i)=>i).filter(i=>i!==weatherTheme).concat(weatherTheme)
 const savedTheme=Number(localStorage.getItem('theme'))
 let theme=Number.isInteger(savedTheme)&&savedTheme>=0&&savedTheme<themes.length?savedTheme:0, status='', seeking=false, busy=false, ignoreUntil=0
 let history=[], lastCover='', lyricRequest=0
 let activity=null, weatherOnly=localStorage.getItem('weatherOnly')==='on', lyricFonts=0
 $: localStorage.setItem('weatherOnly',weatherOnly?'on':'off')
 $: idle=weatherOnly||(native&&(!activity||activity.idle))
 $: if(idle)preview=false
 let mediaSources=[], preferredSource=localStorage.getItem('mediaSource')||'', queuedMediaRefresh=false, mediaGeneration=0
 $: localStorage.setItem('mediaSource',preferredSource)
 function sourceLabel(id){
  const n=id.toLowerCase()
  if(n==='spotify'||n==='spotify.exe'||n.startsWith('spotifyab.spotifymusic_'))return 'Spotify'
  if(n.includes('chrome'))return 'Google Chrome'
  if(n.includes('msedge')||n.startsWith('microsoft.microsoftedge_'))return 'Microsoft Edge'
  if(n.includes('firefox'))return 'Firefox'
  if(n.includes('vlc'))return 'VLC'
  if(n.startsWith('microsoft.zunemusic_'))return 'Медиаплеер Windows'
  if(n.startsWith('appleinc.applemusic_')||n==='applemusic.exe')return 'Apple Music'
  return id.split(/[!\\/]/).at(-1).replace(/\.exe$/i,'')||id
 }
 $: localStorage.setItem('theme',theme)
 $: weatherSkin=theme===weatherTheme
 $: atmosphere=climate(meteo?.current??(native?null:{weather_code:71,is_day:1}))
 $: scene=weatherSkin?atmosphere.kind:theme
 $: skin=weatherSkin?['Погода',themes[theme][1],atmosphere.tint,themes[theme][3]]:themes[theme]||themes[0]
 $: song=native?[current?.cover||a,current?.title||'Медиаплеер',current?.artist||'Включите трек',tint,stamps.map(x=>x.text)]:tracks[track]
 $: lines=song[4]
 $: index=native?stamps.findLastIndex(x=>x.at<=time):Math.floor(time/4)%lines.length
 $: activeLyric=lyrics?(lines[index]||''):''
 $: nextLyric=lyrics?(lines[index+1]||(!native&&lines[0])||''):''
 $: line=activeLyric||song[1]
 $: sung=activeLyric?karaokeParts(native?stamps[index]:{at:index*4,text:activeLyric},native?stamps[index+1]?.at:(index+1)*4,duration):[]
 $: lyricNote=lyrics&&!lines.length&&(!native||current?.spotify)?status:''
 $: measured=fitIslandWidths({availableWidth,idle,title:song[1],artist:song[2],current:activeLyric,next:nextLyric,note:lyricNote,temp,clock,native},measureWidths(skin[1],themedIsland,lyricFonts))
 $: size.set(measured.compact,{hard:followsReducedMotion})
 $: previewSize.set(measured.preview,{hard:followsReducedMotion})
 const measureCanvas=document.createElement('canvas').getContext('2d')
 function measureWidths(themeFont,themed,_fonts){
  return (value,size=13,weight=600,font='island')=>{
   const fontName=font==='heading'||(font==='mini'&&themed)?themeFont:'Inter Variable'
   if(!measureCanvas)return Array.from(value||'').reduce((n,c)=>n+(c.codePointAt(0)>0x2e80?size:size*.58),0)
   measureCanvas.font=weight+' '+size+'px "'+fontName+'", "Inter Variable", "Segoe UI", sans-serif'
   return Math.ceil(measureCanvas.measureText(value||'').width)
  }
 }
 function toggleWeatherOnly(){weatherOnly=!weatherOnly}
 $: temp=meteo?Math.round(meteo.current.temperature_2m)+'°':native?'—°':'−4°'
 $: sky=condition(meteo?.current?.weather_code,meteo?.current?.is_day)
 $: tokens=usageEnabled?info.tokens:null
 $: cost=estimate(tokens)
 function condition(code,day=1){
 if(code==null)return native?[Cloud,'Нет данных']:[CloudSnow,'Небольшой снег']
 if(code<2)return [day?Sun:MoonStar,day?'Ясно':'Ясная ночь']
 if(code<4)return [code===2?CloudSun:Cloud,'Облачно']
 if(code<50)return [CloudFog,'Туман']
 if(code>=95)return [CloudLightning,'Гроза']
 if((code>=71&&code<=77)||code===85||code===86)return [CloudSnow,'Снег']
 return [CloudRain,'Дождь']
 }
 function loadLyrics(s){
 if(native&&!s?.spotify)return
 const id=++lyricRequest
 getLyrics(s).then(data=>{if(id===lyricRequest){stamps=data;status=data.length?'':'Нет текста с таймкодами'}}).catch(e=>{if(id===lyricRequest)status=String(e).includes('404')?'Текст не найден':'LRCLIB недоступен'})
 }
 function toggleLyrics(){
  lyrics=!lyrics
  localStorage.setItem('lyricsEnabled',lyrics?'on':'off')
  if(lyrics&&native&&current?.spotify)loadLyrics(current)
  else{lyricRequest++;stamps=[];status=''}
 }
 function pickMedia(source){
 if(source===preferredSource){show('music');return}
 preferredSource=source;mediaGeneration++
 lyricRequest++;stamps=[];lastCover='';current=null;status=''
 playing=false;duration=time=0;activity=null;ignoreUntil=0;seeking=false
 refresh()
 show('music')
 }
 async function refresh(){
 if(busy){queuedMediaRefresh=true;return}
 busy=true
 const preferred=preferredSource, generation=mediaGeneration
 try{
 const result=await invoke('media',{action:'read',position:0,known:lastCover,source:preferred,previous:current?.source||''})
 if(generation!==mediaGeneration)return
 mediaSources=result?.sources||[]
 const s=result?.current
 if(!s?.title){markMissingMedia();return}
 activity=mediaActivity(activity,s.playing?'playing':'paused',performance.now())
 if(s.key!==current?.key){
 lyricRequest++;stamps=[];track++;tint='#ffb18d';status=''
 if(lyrics&&s.spotify){status='Ищем текст…';loadLyrics(s)}
 }else if(!s.cover)s.cover=current.cover
 if(s.cover&&lastCover!==s.key){lastCover=s.key;accent(s.cover,c=>{if(lastCover===s.key)tint=c})}
 current=s;playing=s.playing;duration=Math.max(0,s.duration)
 if(!seeking&&performance.now()>ignoreUntil)time=s.time
 }catch{if(generation===mediaGeneration){markMissingMedia();status='Нет доступа к медиа Windows'}}finally{
 busy=false
 if(queuedMediaRefresh){queuedMediaRefresh=false;refresh()}
 }
 }
 function markMissingMedia(){
  activity=mediaActivity(activity,'missing',performance.now())
  if(activity.missing>=3||activity.idle)playing=false
  if(activity.idle&&current){lyricRequest++;current=null;duration=time=0;lastCover='';stamps=[]}
  if(activity.idle)status=preferredSource?'Выбранный источник не играет':'Включите музыку или видео'
 }
 async function control(action,position=0){
 const source=current?.source
 if(!source||!current.controls?.[action])return
 try{
  if(!await invoke('media',{action,position,known:'',source,previous:source}))notify('Источник не поддерживает эту команду')
  setTimeout(refresh,220)
 }catch{notify('Источник медиа недоступен')}
 }
 async function monitor(){
 const includeUsage=usageEnabled&&open&&page==='usage'
 try{const data=await invoke('metrics',{includeUsage});info=usageEnabled?data:{...data,tokens:null};history=[...history.slice(-39),info.cpu??0]}catch{info={}}
 }
 let prefs=null,saving=false
 async function behavior(name='read'){
  if(!native||saving)return
  saving=true
  try{
   prefs=await invoke('behavior',{name,enabled:!prefs?.[name]})
  }catch(e){notify('Не удалось обновить настройки Windows')}
  finally{saving=false}
 }
 let city=JSON.parse(localStorage.getItem('city')||'null')
 let query='',results=[],searchNote='', weatherRequest=0,searchRequest=0
 let hw={}, muted=false, notice='',noticeTimer, polling=false, revision=0, controlling=false
 const switchKeys=['wifi','bluetooth','quiet','mic']
 const pending=new Map()
 async function weatherData(){
  if(!city)return
  const req=++weatherRequest
  try{const data=await invoke('forecast',{lat:city.lat,lon:city.lon});if(req===weatherRequest&&data?.current&&climate(data.current).kind!=='waiting')meteo=data}
  catch{if(req===weatherRequest&&!meteo)notify('Погода недоступна')}
 }
 async function search(){
  if(query.trim().length<2){searchNote='Введите хотя бы две буквы';return}
  const req=++searchRequest
  results=[]; searchNote='Поиск…'
  try{
   const data=await invoke('cities',{query:query.trim()})
   if(req!==searchRequest)return
   results=data||[];searchNote=results.length?'':'Город не найден'
  }catch{if(req===searchRequest)searchNote='Сервис поиска недоступен'}
 }
 function selectCity(item){
  city={name:item.name,lat:item.latitude,lon:item.longitude}
  localStorage.setItem('city',JSON.stringify(city));meteo=null;query='';results=[];show('weather');weatherData()
 }
 function notify(text){notice=text;clearTimeout(noticeTimer);noticeTimer=setTimeout(()=>notice='',3200)}
 async function readSystem(){
  if(!native||controlling||polling)return
  polling=true;const start=revision
  try{
   const state=await invoke('system',{action:'read',value:0,key:''})
   if(start!==revision||!state)return
   hw=state;muted=!!state.mute;vol=state.volume??0;light=state.light??0;flags=switchKeys.map(k=>state[k])
  }catch{notify('Не удалось прочитать параметры Windows')}
  finally{polling=false;if(start!==revision&&!controlling)readSystem()}
 }
 async function change(action,value=0,key=''){
  if(!native)return
  revision++;pending.set(action,{action,value:Number(value),key})
  if(controlling)return
  controlling=true
  while(pending.size){
   const [id,cmd]=pending.entries().next().value
   pending.delete(id)
   try{
    if(['wifi','bluetooth'].includes(id)&&!await invoke('request_radio'))throw 'Нет разрешения на управление радиомодулями'
    await invoke('system',cmd)
    if(id==='output')show('home')
   }catch(e){notify(String(e))}
  }
  controlling=false;readSystem()
 }
 function toggle(i){
  if(flags[i]==null)return
  flags[i]=!flags[i];change(switchKeys[i],flags[i])
 }
 let radioRows=[],radioNote='',radioBusy=false,radioRequest=0,radioState='',joining=''
 $: radioIndex=page==='wifi'?0:page==='bluetooth'?1:-1
 $: radioOn=radioIndex>=0?flags[radioIndex]:null
 $: watchRadio(page,open,radioOn)
 function watchRadio(name,visible,on){
  const next=visible&&['wifi','bluetooth'].includes(name)?name+'-'+on:''
  if(next===radioState)return
  radioState=next;radioRequest++;radioBusy=false;radioRows=[];radioNote='';joining=''
  if(next&&on)loadRadio()
 }
 function context(e){
  const button=e.target.closest('[data-radio]')
  if(!button){show('settings');return}
  const i=Number(button.dataset.radio)
  if(flags[i]&&!controlling)toggle(i)
 }
 async function loadRadio(){
  if(!open||!radioOn||radioBusy||radioIndex<0)return
  const request=++radioRequest
  radioBusy=true
  try{
   const data=native?await invoke('wireless',{action:page,key:''}):{rows:page==='wifi'?[{name:'Home 5G',connected:true,quality:94,protected:true},{name:'Studio',quality:68,protected:true}]:[{name:'Headphones',connected:true},{name:'Keyboard',le:true}]}
   if(request!==radioRequest)return
   radioRows=data.rows||[]
   radioNote=data.restricted?'Windows ограничила список сетей. Проверьте доступ к местоположению или откройте сети Windows.':data.error?'Не удалось получить все сети Wi-Fi.':''
  }catch(e){if(request===radioRequest)radioNote=String(e)}
  finally{if(request===radioRequest)radioBusy=false}
 }
 async function wirelessAction(action,key=''){
  if(!native){notify('Доступно в приложении Windows');return}
  if(action==='connect')joining=key
  try{
   await invoke('wireless',{action,key})
   if(action==='connect'&&page==='wifi'){
    for(let i=0;i<5&&joining===key;i++){
     await new Promise(resolve=>setTimeout(resolve,1300))
     if(joining!==key)return
     await loadRadio()
     if(radioRows.some(r=>r.key===key&&r.connected))return
    }
    if(joining===key)notify('Подключение пока не подтверждено')
   }
  }catch(e){notify(String(e))}
  finally{if(joining===key)joining=''}
 }



 function adjust(v){
  if(native&&hw.volume==null)return
  vol=Math.min(100,Math.max(0,Number(v)));if(vol)muted=false;change('volume',vol)
 }
 function wheel(e){
  if(page==='tgproxy'||page==='zapret'||e.target.closest('.scroll,.lyric-scroll,.verse-line,input[type=text]')||page==='cities'||radioIndex>=0)return
  e.preventDefault();adjust(vol-Math.sign(e.deltaY)*3)
 }
  $: p=Math.max(0,$amount)
 $: availableWidth=Math.max(1,width-24)
 $: musicPanel=page==='music'
 $: full=musicPanel?measured.detail:Math.min(availableWidth,444)
 $: panelWidth=musicPanel?full:414
 $: peek.set(preview&&!idle?1:0,{hard:followsReducedMotion})
 $: previewAmount=Math.min(1,Math.max(0,$peek))
 $: small=Math.min(availableWidth,$size+($previewSize-$size)*previewAmount)
 $: base=44+((activeLyric||nextLyric?121+previewWordsHeight:112)-44)*previewAmount
 $: panelLimit=Math.max(100,Math.min(634,height-32))
 $: tall=musicPanel?Math.min(panelLimit,Math.max(100,panelHeight+8)):panelLimit
 $: ratio=musicPanel?1:Math.min(1,(full-2)/panelWidth,(tall-2)/622)
 function show(name='home',state=true){
  if(state&&native)readSystem();if(name==="settings"&&native)behavior();hoverState.reset(); open=state; page=name; preview=false; amount.set(state?1:0)
 }
 function enter(){if(!native)hoverState.sync(true,eligible())}
 function leave(){if(!native)hoverState.sync(false,eligible())}
 function begin(e){
  if(e.button||e.target.closest('input,select,button:not(.handle),.lyric-scroll')||drag)return
  hoverState.reset(); suppress=false
  drag={y:e.clientY,last:e.clientY,t:e.timeStamp,start:p,v:0}
  box.setPointerCapture(e.pointerId)
 }
 function move(e){
  if(!drag)return
  let dy=e.clientY-drag.y
  if(!suppress&&Math.abs(dy)<5)return
  suppress=true
  drag.v=(e.clientY-drag.last)/Math.max(1,e.timeStamp-drag.t)
  drag.last=e.clientY;drag.t=e.timeStamp
  amount.set(Math.max(0,Math.min(1.025,drag.start+dy/(tall-base))),{hard:true})
 }
 function end(e){
  if(!drag)return
  const v=e.timeStamp-drag.t<100?drag.v:0
  drag=null
  if(suppress)show(page,Math.abs(v)>.55?v>0:p>.43)
  else if(!open)show()
  else if(e.clientY>box.getBoundingClientRect().bottom-38)show('home',false)
 }
 function next(d){if(native)return control(d>0?'next':'prev');track=(track+d+3)%3;time=0;playing=true;weatherOnly=false}
 function mute(){muted=!muted;change('mute',muted)}
 function back(){if(page==='sources')show('music');else if(page==='cities')show('weather');else show('home',page!=='home'&&open)}
 onMount(()=>{
  let last=performance.now(), stopped=false
  document.fonts?.ready.then(()=>{if(!stopped)lyricFonts++})
  const motionChange=e=>followsReducedMotion=e.matches
  reducedMotion.addEventListener('change',motionChange)
  const tick=setInterval(()=>{
   const t=performance.now()
   if(native){activity=advanceMediaIdle(activity,t);if(playing&&!seeking&&duration>0)time=Math.min(duration,time+(t-last)/1000)}else if(playing&&!idle){time+=(t-last)/1000;if(time>=196)next(1)}
   last=t;now=new Date()
  },100)
  async function hitTest(){
   let ignored, outside=true, lastSample=performance.now()
   while(!stopped){
    try{
     if(performance.now()-lastSample>800)ignored=undefined
     const pos=await withDeadline(invoke('island_pointer'))
     if(stopped)return
     lastSample=performance.now()
     if(!pos||!box){
      hoverState.reset()
      ignored=undefined
     }else{
      const inside=physicalHit(pos,box.getBoundingClientRect(),window.devicePixelRatio)
      if(inside!==null){
       outside=!drag&&!inside
       hoverState.sync(inside,eligible())
       if(outside!==ignored){await withDeadline(win.setIgnoreCursorEvents(outside));ignored=outside}
      }
     }
    }catch{
     // A locked desktop or a restarting WebView can fail a sample. Retry
     // rather than leaving the window permanently click-through.
     ignored=undefined
     hoverState.reset()
    }
    await new Promise(resolve=>setTimeout(resolve,outside?40:23))
   }
  }
  if(native){
 void hitTest()
 const hideOff=listen("island-hidden",()=>{drag=null;show("home",false)})
 const off=listen('spectrum',e=>spectrum=e.payload)
 refresh();monitor();weatherData();readSystem()
 const radioTimer=setInterval(()=>{if(radioOn)loadRadio()},10000)
 const sys=setInterval(()=>{if(open||preview)readSystem()},2200)
 const a=setInterval(refresh,1100),b=setInterval(monitor,3000),c=setInterval(weatherData,900000)
 return ()=>{stopped=true;reducedMotion.removeEventListener('change',motionChange);clearInterval(tick);clearInterval(radioTimer);clearInterval(sys);clearInterval(a);clearInterval(b);clearInterval(c);off.then(f=>f());hideOff.then(f=>f());hoverState.reset()}
 }
  return ()=>{stopped=true;reducedMotion.removeEventListener('change',motionChange);clearInterval(tick);hoverState.reset()}
 })
</script>
<svelte:window bind:innerWidth={width} bind:innerHeight={height} on:keydown={e=>{if(e.key==='Escape')back()}} on:blur={()=>{if(open)show('home',false)}} on:pointerdown={e=>{if(!box.contains(e.target))show('home',false)}}/>
{#if !native}<div class="wall"></div>{/if}
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="island main-island" class:themed-island={themedIsland} class:static-theme={!animateTheme} bind:this={box} class:paused={!playing} class:moving={p>0||open} class:rest={p===0&&!open} class:dragging={drag&&suppress} data-theme={weatherSkin?'weather':theme} data-sky={atmosphere.kind} data-night={!atmosphere.day} style:--font={skin[1]} style:--accent={theme?skin[2]:song[3]} style:--p={p}
 style:width={small+(full-small)*p+'px'} style:height={base+(tall-base)*p+'px'} style:border-radius={22+13*p+'px'}
 on:pointerenter={enter} on:pointerleave={leave} on:pointerdown={begin} on:pointermove={move} on:pointerup={end} on:pointercancel={()=>{drag=null;show(page,open)}}
 on:contextmenu|preventDefault={context} on:wheel={wheel}>
 <ThemeScene theme={scene} animate={animateTheme} visible={themedIsland||p>0}/>{#if notice&&open}<div class="toast" role="status">{notice}</div>{/if}<div class="ornament" aria-hidden="true">{skin[3]}</div>
 <div class="mini" style:--accent={themedIsland&&theme?skin[2]:song[3]} class:expanded={preview&&!idle} inert={open||p>.12} style:opacity={1-p*4}>
 {#if idle}<svelte:component this={sky[0]} size={18}/><b>{temp}</b><span>{clock}</span>
 {:else}
 <button class="art" aria-label="Открыть плеер" on:click={()=>show('music')}>{#key track}<img src={song[0]} alt=""/>{/key}</button>
 <div class="caption" class:caption-lyrics={!preview&&activeLyric}>
  {#if preview}<b class="rise">{song[1]}</b><small>{song[2]}</small>
  {:else if activeLyric}{#key track+':'+index}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard scroll) -->
  <div class="lyric-scroll compact-line" role="region" aria-label="Строка песни" tabindex="0">{@render karaoke()}</div>{/key}
  {:else}<b class="rise">{song[1]}</b>{/if}
 </div>
 <div class="bars" class:live={native}>{#each [4,7,3,6,2,5,1] as n,i}<i style:height={native?3+spectrum[i]*23+"px":null} style:animation-duration={.33+n*.073+'s'} style:animation-delay={-n*.21+'s'}></i>{/each}</div>
 <button class="persistent" on:click={()=>show("weather")}><svelte:component this={sky[0]} size={15}/>{temp}<b>{clock}</b></button>
 {#if preview}
 <div class="transport">{@render controls()}</div>
 {#if activeLyric||nextLyric}
 <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard scroll) -->
 <div class="hover-words lyric-scroll" bind:offsetHeight={previewWordsHeight} role="region" aria-label="Текст мини-плеера" tabindex="0">
 {#key track+':'+index}{#if activeLyric}{@render karaoke()}{/if}{#if nextLyric}<div class="next-lyric">{nextLyric}</div>{/if}{/key}
 </div>{/if}
 {/if}
 {/if}
 </div>
 <div class="panel" class:net-home={page==="home"} class:music-panel={musicPanel} bind:offsetHeight={panelHeight} style:--music-height={panelLimit+'px'} style:width={panelWidth+'px'} inert={!open||p<.65} style:transform={'translateX(-50%) scale('+ratio+')'} style:opacity={(p-.23)*1.45}>
 {#key page}
 {#if page==='home'}
 <header><div><strong>{clock}</strong><small>{now.toLocaleDateString('ru',{weekday:'long',day:'numeric',month:'long'})}</small></div>
 <button class="brand" aria-label="Темы" on:click={()=>show('themes')}><Palette size={17}/> {skin[0]}</button>
 <button class="circle" aria-label="Настройки" on:click={()=>show('settings')}><Settings2 size={20}/></button></header>
 <div class="row switches">
 {#each [Wifi,Bluetooth,Moon,MicOff] as Icon,i}
 <button class:active={flags[i]} data-radio={i<2?i:undefined} aria-pressed={i<2?undefined:flags[i]} aria-label={['Wi-Fi','Bluetooth','Не беспокоить','Выключить микрофон'][i]} title={i<2?'ЛКМ — открыть меню · ПКМ — выключить':['','','Не беспокоить','Выключить микрофон'][i]} disabled={i>=2&&flags[i]==null} on:click={()=>i<2?show(switchKeys[i]):toggle(i)}>
 <svelte:component this={Icon} size={21}/>{#if i<2}<div><b>{i?'Bluetooth':'Wi-Fi'}</b><small>{flags[i]==null?'Недоступно':flags[i]?'Включён':'Выключен'}</small></div><ChevronRight size={13}/>{/if}</button>
 {/each}
 </div>
 <div class="levels">
 <div class="level"><button aria-label="Звук" disabled={native&&hw.volume==null} on:click={mute}>{#if vol&&!muted}<Volume2 size={19}/>{:else}<VolumeX size={19}/>{/if}</button><input aria-label="Громкость" type="range" disabled={native&&hw.volume==null} value={vol} on:input={e=>adjust(e.currentTarget.value)} style:--value={(muted?0:vol)+'%'}/><b>{native&&hw.volume==null?'—':vol+'%'}</b>
 <button class="audio-select" aria-label="Устройство вывода" title={hw.outputs?.find(d=>d.active)?.name||'Устройство вывода'} on:click={()=>show('outputs')}><Headphones size={17}/><ChevronRight size={14}/></button></div>
 <div class="level"><Sun size={19}/><input aria-label="Яркость" type="range" disabled={native&&hw.light==null} value={light} on:input={e=>{light=Number(e.currentTarget.value);change('light',light)}} style:--value={light+'%'}/><b>{native&&hw.light==null?'—':light+'%'}</b></div>
 </div>
 <div class="widgets">
 <button on:click={()=>show('usage')}><Terminal size={18}/><div>Codex<small>{cost?.total!=null?'≈ '+usd(cost.total):tokens?'За сессию':'Нет сессии'}</small></div><b>{compact(tokens?.total)}</b></button>
 <button on:click={()=>show('resources')}><Cpu size={18}/><div>CPU {info.cpu??'—'}%<small>RAM {info.ram??'—'}%</small></div><div class="spark">{#each history.slice(-14) as h}<i style:height={Math.max(3,h*.29)+'px'}></i>{/each}</div></button>
 </div>
 <NetworkTools {page} {open} {show}/>
 <section class="player">
 <div class="row"><button class="media" on:click={()=>show('music')}>{#key track}<img src={song[0]} alt=""/><div><b>{song[1]}</b><small>{song[2]}</small></div>{/key}</button>
 <div class="transport">{@render controls()}</div></div>
 {@render seek()}
 <button class="verse" on:click={()=>show('music')}>{#if native}{@render meter()}{:else}<AudioLines size={17}/>{/if}{#key track+':'+index}<span class="verse-line">{#if activeLyric}{@render karaoke()}{:else}{line}{/if}</span>{/key}<ChevronRight size={15}/></button>
 </section>
 {@render weather()}
 {:else}
 <header><button class="circle" aria-label="Назад" on:click={back}><ChevronLeft/></button><b>{page==='music'?'Плеер':({zapret:'Zapret',tgproxy:'TG WS Proxy',wifi:'Wi-Fi',bluetooth:'Bluetooth',cities:'Выбор города',outputs:'Устройство вывода',weather:'Погода',themes:'Оформление',usage:'Токены Codex',resources:'Ресурсы компьютера',sources:'Источники медиа'})[page]||'Настройки'}</b>{#if page==='music'&&native}<button class="source-pill" title="Выбрать источник медиа" aria-label="Выбрать источник медиа" on:click={()=>show('sources')}><Music2 size={15}/><span>{current?.source?sourceLabel(current.source):preferredSource?sourceLabel(preferredSource):'Авто'}</span><ChevronRight size={13}/></button>{:else}<span class="spacer"></span>{/if}</header>
 {#if page==='music'}
 <div class="detail">
 <div class="detail-track">
 {#key track}<img class="large" src={song[0]} alt=""/><div class="detail-meta"><h2 title={song[1]}>{song[1]}</h2><small title={song[2]}>{song[2]}</small></div>{/key}
 {#if native}<div class="equalizer">{@render meter()}</div>{/if}
 </div>
 {#if activeLyric||nextLyric||lyricNote}
 <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard scroll) -->
 <div class="words lyric-scroll" role="region" aria-label="Текст песни" tabindex="0">
 {#key track+':'+index}
 {#if activeLyric}<div class="current">{@render karaoke()}</div>{/if}
 {#if nextLyric}<div class="next-lyric">{nextLyric}</div>{/if}
 {#if lyricNote}<div>{lyricNote}</div>{/if}
 {/key}
 </div>
 {/if}
 {@render seek()}<div class="transport">{@render controls()}</div>
 </div>
 {:else if page==='sources'}
 <section class="source-list scroll">
 <button aria-pressed={!preferredSource} on:click={()=>pickMedia('')}><AudioLines size={18}/><div><b>Автоматически</b><small>Показывать активное медиа Windows</small></div>{#if !preferredSource}<Check size={17}/>{/if}</button>
 {#each mediaSources as source (source.id)}
 <button aria-pressed={preferredSource===source.id} title={source.id} on:click={()=>pickMedia(source.id)}><Music2 size={18}/><div><b>{sourceLabel(source.id)}</b><small>{source.playing?'Воспроизводится':'На паузе или ожидает'}</small></div>{#if preferredSource===source.id}<Check size={17}/>{/if}</button>
 {/each}
 {#if preferredSource&&!mediaSources.some(x=>x.id===preferredSource)}<button aria-pressed="true" disabled><Music2 size={18}/><div><b>{sourceLabel(preferredSource)}</b><small>Нет активной медиасессии</small></div><Check size={17}/></button>{/if}
 {#if !mediaSources.length}<p>Запустите музыку или видео. Здесь появятся приложения, которые передают медиасессию в Windows.</p>{/if}
 </section>
 {:else if radioIndex>=0}
 <section class="radio-power behavior">
 <button data-radio={radioIndex} role="switch" aria-checked={!!radioOn} disabled={radioOn==null||controlling} on:click={()=>toggle(radioIndex)}>
 <div>{#if radioIndex===0}<Wifi size={21}/>{:else}<Bluetooth size={21}/>{/if}
 <b>{radioOn==null?'Модуль недоступен':radioOn?'Включён':'Выключен'}</b></div><span></span>
 </button>
 </section>
 {#if radioOn}
 <div class="radio-heading"><b>{radioIndex===0?'Доступные сети':'Сопряжённые устройства'}</b>
 <button class:loading={radioBusy} aria-label="Обновить список" disabled={radioBusy} on:click={loadRadio}><RefreshCw size={17}/></button></div>
 <section class="radio-list scroll">
 {#each radioRows as item}
 <button class:connected={item.connected} disabled={radioIndex===0&&(item.connected||!!joining)} on:click={()=>wirelessAction(radioIndex===1?'settings-bluetooth':item.key?'connect':'available',item.key)}>
 <span class="radio-icon">{#if radioIndex===0}<Wifi size={19}/>{:else}<Bluetooth size={19}/>{/if}</span>
 <span class="radio-copy"><b>{item.name}</b>
 <small>{#if item.connected}Подключено{:else if radioIndex===1}Сопряжено{:else if joining&&joining===item.key}Подключение…{:else if item.key}Сохранено · Подключить{:else}Открыть сети Windows{/if}{item.le?' · BLE':''}{item.quality!=null?' · '+item.quality+'%':''}</small></span>
 {#if item.protected}<LockKeyhole size={15}/>{/if}
 {#if item.connected}<Check size={18}/>{:else if item.key}<ChevronRight size={16}/>{:else}<ArrowUpRight size={16}/>{/if}
 </button>
 {:else}{#if !radioNote}
 <p>{radioBusy?'Загрузка…':radioIndex===0?'Сети не найдены':'Сопряжённых устройств нет'}</p>{/if}
 {/each}
 {#if radioNote}<p>{radioNote}</p>{/if}
 </section>
 {:else}
 <div class="radio-empty">{#if radioIndex===0}<Wifi size={44}/>{:else}<Bluetooth size={44}/>{/if}
 <p>{radioOn==null?'Проверьте устройство в параметрах Windows':radioIndex===0?'Включите Wi-Fi, чтобы увидеть сети':'Включите Bluetooth, чтобы увидеть устройства'}</p></div>
 {/if}
 <div class="radio-links">
 {#if radioIndex===0&&radioOn}<button on:click={()=>wirelessAction('available')}>Все сети Windows <ArrowUpRight size={16}/></button>{/if}
 <button on:click={()=>wirelessAction('settings-'+page)}>{radioIndex===0?'Параметры Wi-Fi':'Добавление и управление устройствами'}<ArrowUpRight size={16}/></button>
 </div>
 {:else if page==='outputs'}
 <section class="options scroll">
 {#each hw.outputs||[] as device}
 <button aria-pressed={device.active} on:click={()=>change('output',0,device.id)}><Speaker size={19}/><span>{device.name}</span>{#if device.active}<Check size={18}/>{/if}</button>
 {:else}<p>{native?'Нет активных устройств':'Доступно в приложении Windows'}</p>{/each}
 </section>
 <small>Выход для системных звуков и музыки</small>
 {:else if page==='cities'}
 <form class="city-search" on:submit|preventDefault={search}><input aria-label="Город" type="text" maxlength="90" placeholder="Название города" bind:value={query} on:input={()=>{searchRequest++;results=[];searchNote=''}}/><button aria-label="Найти"><Search size={20}/></button></form>
 {#if searchNote}<small>{searchNote}</small>{/if}
 {#if results.length}<section class="options scroll">
 {#each results as item}
 <button on:click={()=>selectCity(item)}><MapPin size={18}/><span>{item.name}<small>{[item.admin1,item.country].filter(Boolean).join(', ')}</small></span></button>
 {/each}
 </section>{/if}
 {:else if page==='weather'}
 {#if native}<button class="location" on:click={()=>show('cities')}><MapPin size={17}/>{city?.name||'Выберите город'}<ChevronRight size={17}/></button>{/if}
 {@render weather()}
 {#if meteo}
 <div class="row stats"><section><Wind/> {Math.round(meteo.current.wind_speed_10m)} м/с</section><section><Droplets/> {meteo.current.relative_humidity_2m}%</section><section><Eye/> {Math.round(meteo.current.visibility/1000)} км</section></div>
 <section class="forecast">{#each meteo.daily.time as day,i}<div class="row">{i===0?'Сегодня':new Date(day).toLocaleDateString('ru',{day:'numeric',month:'short'})}<svelte:component this={condition(meteo.daily.weather_code[i])[0]} size={19}/><small>{Math.round(meteo.daily.temperature_2m_min[i])}°</small>{Math.round(meteo.daily.temperature_2m_max[i])}°</div>{/each}</section>
 <small>Прогноз · Open-Meteo</small>{:else}<small>{native?'Прогноз недоступен':'Демо · Прогноз доступен в приложении'}</small>{/if}
 {:else if page==='themes'}
 <div class="theme-sample" class:colored={themedIsland} data-theme={weatherSkin?'weather':theme} data-sky={atmosphere.kind} data-night={!atmosphere.day} style:--font={skin[1]} style:--p={themedIsland?1:0} style:--accent={themedIsland&&theme?skin[2]:song[3]}>
 <ThemeScene theme={scene} animate={animateTheme} visible={themedIsland}/>
 <div class="sample-content"><svelte:component this={sky[0]} size={16}/><b>{temp}</b><span>{clock}</span><AudioLines size={17}/></div>
 </div>
 <div class="skins with-weather scroll" aria-label="Темы оформления">{#each themeDisplayOrder as i}{@const t=themes[i]}
 <button class:black-hole={i===11} style:font-family={t[1]} style:--tone={t[2]} aria-pressed={i===theme} on:click={()=>theme=i}><span>{t[3]}</span>{t[0]}{#if theme===i}<Check size={16}/>{/if}</button>
 {/each}</div>
 <section class="behavior theme-controls">
 <button role="switch" aria-checked={themedIsland} on:click={()=>themedIsland=!themedIsland}>Применять тему к островку<span></span></button>
 <button role="switch" aria-checked={animateTheme} on:click={()=>themeMotion=animateTheme?'off':'on'}>Анимации темы<span></span></button>
 </section>
 {:else if page==='zapret'||page==='tgproxy'}
 <NetworkTools {page} {open} {show}/>
 {:else if page==='usage'}
 <section class="behavior theme-controls"><button role="switch" aria-checked={usageEnabled} on:click={()=>{usageEnabled=!usageEnabled;monitor()}}>Читать локальную статистику Codex<span></span></button></section>
 <section class="report token-report"><Terminal/><small>Последняя локальная сессия Codex</small><strong>{number(tokens?.total)}</strong> токенов
 {#if tokens}
 <div class="meter"><div style:width={100*tokens.input/Math.max(1,tokens.total)+'%'}></div></div>
 <div class="row"><span>Вход без кэша</span><b>{number(Math.max(0,tokens.input-tokens.cached-(tokens.write||0)))}</b><b>{usd(cost?.parts[0])}</b></div>
 <div class="row"><span>Чтение кэша</span><b>{number(tokens.cached)}</b><b>{usd(cost?.parts[1])}</b></div>
 <div class="row"><span>Ответ</span><b>{number(tokens.output)}</b><b>{usd(cost?.parts[2])}</b></div>
 {#if tokens.write>0}<div class="row"><span>Запись кэша</span><b>{number(tokens.write)}</b><b>{usd(cost?.parts[3])}</b></div>{/if}
 <div class="amount"><small>Оценка по тарифам API</small><strong>{cost?.total!=null?'≈ '+usd(cost.total):'Нет оценки'}</strong></div>
 <small>{cost?.models||'Модель неизвестна'} · {cost?.total!=null?'Standard · токены этой сессии':'Нет тарифа для этой сессии'}</small>
 <small>Это не списания Codex и не стоимость подписки.{tokens.write>0?' Запись кэша рассчитана на 30 мин.':''}</small>
 {#if tokens.stamp}<small>Последняя запись · {new Date(tokens.stamp).toLocaleString('ru')}</small>{/if}
 {:else}<p>{usageEnabled?'Нет данных сессии Codex на этом устройстве.':'Чтение локальной статистики выключено.'}</p>{/if}</section>
 {:else if page==='resources'}
 <section class="report"><Cpu/><small>Загрузка процессора</small><strong>{info.cpu??'—'}%</strong>
 <div class="spark">{#each history as h}<i style:height={Math.max(3,h)+'%'}></i>{/each}</div>
 <small>До двух минут · интервал 3 секунды</small></section>
 <section class="report"><small>Оперативная память</small><strong>{info.ram??'—'}%</strong>
 <div class="meter"><div style:width={(info.ram||0)+'%'}></div></div>
 {#if info.memory}{((info.memory-info.free)/2**30).toFixed(1)} из {(info.memory/2**30).toFixed(1)} ГБ{/if}</section>
 {:else}
 <section class="options" class:compact={native}>
 <button on:click={()=>show('themes')}><Palette size={18}/>Оформление · {skin[0]}<ChevronRight/></button>
 {#if native}<button on:click={()=>show('cities')}><MapPin size={18}/>Город · {city?.name||'Выберите город'}<ChevronRight/></button>{/if}
 {#if native}<button on:click={()=>show('sources')}><Music2 size={18}/>Источники медиа<ChevronRight/></button>{/if}
 <button on:click={()=>hover=!hover}>Плеер при наведении {#if hover}<Check/>{/if}</button>
 <button on:click={toggleLyrics}>Текст песен Spotify {#if lyrics}<Check/>{/if}</button>
 <button on:click={toggleWeatherOnly}>Показывать погоду вместо музыки {#if weatherOnly}<Check/>{/if}</button>
 </section>
 {#if native}
 <section class="behavior">
 {#each [['startup','Запускать при входе в Windows'],['games','Скрывать в полноэкранных играх'],['video','Скрывать при просмотре видео']] as setting}
 <button role="switch" aria-checked={!!prefs?.[setting[0]]} disabled={saving||!prefs} on:click={()=>behavior(setting[0])}>{setting[1]}<span></span></button>
 {/each}
 </section>
 {/if}
 {#if !native}<section class="options">{#each tracks as t,i}<button on:click={()=>next(i-track)}><Music2 size={18}/>{t[1]}{#if track===i&&!idle}<Check/>{/if}</button>{/each}</section>
 <small>Index · Демо</small>{:else}<small>Медиа Windows · {current?.source?sourceLabel(current.source):"Ожидание источника"}</small><small>Погода · {city?.name||'Выберите город'} · Open-Meteo</small>{/if}
 {#if native}<button class="exit" on:click={()=>invoke("quit")}><Power size={17}/> Завершить Index</button>{/if}
 {/if}
 {/if}
 {/key}
 <button class="handle" aria-label="Свернуть" on:click={e=>{if(!e.detail)show('home',false)}}></button>
 </div>
</div>

{#snippet meter()}
 <div class="bars live">{#each spectrum as h}<i style:height={3+h*19+'px'}></i>{/each}</div>
{/snippet}
{#snippet karaoke()}
 <span class="karaoke" aria-label={activeLyric}>
 {#if followsReducedMotion||!sung.length}{activeLyric}
 {:else}{#each sung as part}{#if part.text.trim()}<span class="syllable" aria-hidden="true" style:--fill={syllableFill(part,time)*100+'%'}>{part.text}</span>{:else}{part.text}{/if}{/each}{/if}
 </span>
{/snippet}
{#snippet controls()}
 <button disabled={native&&!current?.controls?.prev} aria-label="Предыдущий" on:click={()=>next(-1)}><SkipBack size={18} fill="currentColor"/></button>
 <button class="play" disabled={native&&!current?.controls?.toggle} aria-label={playing?'Пауза':'Играть'} on:click={()=>{if(native)return control('toggle');playing=!playing;weatherOnly=false}}>{#if playing}<Pause size={20} fill="currentColor"/>{:else}<Play size={20} fill="currentColor"/>{/if}</button>
 <button disabled={native&&!current?.controls?.next} aria-label="Следующий" on:click={()=>next(1)}><SkipForward size={18} fill="currentColor"/></button>
{/snippet}
{#snippet seek()}
 <div class="seek"><small>{fmt(time)}</small><input type="range" aria-label="Позиция" max={duration||1} disabled={!duration||(native&&!current?.controls?.seek)} step=".1" bind:value={time} on:input={()=>seeking=true} on:change={e=>{seeking=false;if(native){ignoreUntil=performance.now()+800;control("seek",+e.currentTarget.value)}}} on:pointercancel={()=>seeking=false} style:--value={100*time/(duration||1)+"%"}/><small>{fmt(duration)}</small></div>
{/snippet}
{#snippet weather()}
 <button class="weather" class:rain={sky[0]===CloudRain} class:big={page==='weather'} on:click={()=>show(page==='weather'&&native?'cities':'weather')}>
 {#if sky[0]===CloudSnow||sky[0]===CloudRain}{#each Array(36) as _,i}<i style:left={i*37%100+'%'} style:animation-delay={-i*.72+'s'} style:animation-duration={4+i%6+'s'}></i>{/each}
 {/if}<div class="row"><strong>{temp}</strong><div><b>{city?.name||'Выберите город'}</b><small>{sky[1]}</small></div><svelte:component this={sky[0]} size={40} strokeWidth={1.4}/></div>
 {#if page==='weather'&&meteo}<span>Ощущается как {Math.round(meteo.current.apparent_temperature)}°</span>{/if}
 <div class="row hours">{#each [CloudSnow,CloudSnow,Cloud,MoonStar,Cloud,MoonStar] as Icon,i}
 {@const idx=(meteo?Number(meteo.current.time.slice(11,13)):now.getHours())+i}
 <div><small>{i?pad(idx%24)+':00':'Сейчас'}</small><svelte:component this={meteo?condition(meteo.hourly.weather_code[idx],meteo.hourly.is_day[idx])[0]:Icon} size={18}/><b>{meteo?Math.round(meteo.hourly.temperature_2m[idx]):native?"—":-4-Math.floor(i*.7)}°</b></div>{/each}</div>
 </button>
{/snippet}
