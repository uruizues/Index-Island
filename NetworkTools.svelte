<script>
 import {onDestroy} from 'svelte'
 import {invoke,isTauri} from '@tauri-apps/api/core'
 import {ShieldCheck,Send,ChevronRight,RefreshCw,FolderOpen,Power,ArrowUpRight,Save,Settings2,Download} from '@lucide/svelte'
 export let page
 export let open
 export let show
 const native=isTauri()
 const offline={
  zap:{path:'Zapret',installed:true,version:'1.10.3',state:'running',strategy:'general',updates:true,game:null,missing:[]},
  tg:{path:'TgWsProxy_windows.exe',version:'1.12.0',installed:true,configured:true,running:false,port:1443,pool_size:4,buf_kb:256,h2:true,check_updates:true,cfproxy:true,verbose:false}}
 let zap={},tg={},form={},dirty=false,busy=false,reading=false,message='',error='',timer,done=false,confirmStop=false
 let release=null,phase='',releaseError=''
 $: if(release && (release.page!==page||release.current!==(tool.version||null)||release.path!==(tool.path||null)))release=null
 async function update(install=false){
  if(busy||reading)return
  if(!native){note('Доступно в приложении Windows');return}
  busy=true;releaseError='';message=''
  phase=install?'Загрузка и проверка SHA-256…':'Проверяем GitHub…'
  const target=page
  try{
   const result=await invoke('network_tools',{action:target==='zapret'?'zap-release':'tg-release',settings:install?release:null})
   if(done||target!==page)return
   if(install){
    release=null
    await refresh(true)
    note(target==='zapret'?'Файлы установлены. Выберите стратегию в service.bat.':'TG WS Proxy установлен. Можно запускать.')
   }else{
    release={...result,page:target,current:tool.version||null,path:tool.path||null}
   }
  }catch(e){releaseError=String(e);release=null}
  finally{phase='';busy=false}
 }
 const states={running:'Работает',stopped:'Остановлена',missing:'Не установлена',pending:'Переключается',unknown:'Нет доступа'}
 const fields=[['port','Порт',1024,65535],['pool_size','Пул соединений',0,64],['buf_kb','Буфер, КБ',4,4096]]
 const switches=[['h2','HTTP/2'],['cfproxy','Cloudflare Proxy'],['check_updates','Проверка обновлений'],['verbose','Подробный журнал']]
 $: ready=!!tg.configured&&!tg.running&&!busy
 $: tool=page==='zapret'?zap:tg
 $: toolName=page==='zapret'?'Zapret':'TG WS Proxy'
 $: if(open)refresh()
 async function refresh(force=false){
  if(reading||done)return
  reading=true
  try{
   const data=native?await invoke('network_tools',{action:force===true?'rescan':'read',settings:null}):offline
   if(!data?.zap||!data?.tg)return
   if(tg.path!==data.tg.path)dirty=false
   zap=data.zap;tg=data.tg
   if(!dirty)form={...tg}
   if(!tg.managed)confirmStop=false
   error=''
  }catch{error='Не удалось прочитать состояние'}
  finally{reading=false}
 }
 const loop=setInterval(()=>{if(open)refresh()},3300)
 onDestroy(()=>{done=true;clearInterval(loop);clearTimeout(timer)})
 function note(text){message=text;clearTimeout(timer);timer=setTimeout(()=>message='',6000)}
 async function act(action){
  if(busy)return
  if(!native){note('Доступно в приложении Windows');return}
  if(action==='tg-stop'&&!confirmStop){confirmStop=true;note('Повторите нажатие, чтобы завершить процесс прокси');return}
  confirmStop=false;busy=true;message=''
  try{
   if(action==='tg-save'||(action==='tg-start'&&dirty)){
    await invoke('network_tools',{action:'tg-save',settings:Object.fromEntries([...fields,...switches].map(([key])=>[key,form[key]]))})
    dirty=false;note('Настройки сохранены')
   }
   if(action!=='tg-save')await invoke('network_tools',{action,settings:null})
   if(action==='zap-game')note('Для применения переустановите стратегию через service.bat')
   if(action==='zap-updates')note('Настройка проверки обновлений изменена')
   if(['zap-start','zap-stop','zap-restart'].includes(action))note('Запрос передан службе Windows')
   await refresh()
  }catch(e){note(String(e))}
  finally{busy=false}
 }
</script>

{#if page==='home'}
 <div class="net-row">
 {#each [['zapret','Zapret',ShieldCheck,zap.state==='running'],['tgproxy','TG WS Proxy',Send,tg.running]] as t}
 <button aria-label={t[1]} on:click={()=>show(t[0])}>
 <svelte:component this={t[2]} size={17}/><b>{t[1]}</b><i class:active={t[3]}></i><ChevronRight size={14}/>
 </button>
 {/each}
 </div>
{:else}
 <div class="net-page scroll">
 <section class="summary">
 <div class="title">
 {#if page==='zapret'}<ShieldCheck size={26}/>{:else}<Send size={24}/>{/if}
 <div><b>{toolName}{tool.version?' · '+tool.version:''}</b>
 <small><i class:active={page==='zapret'?zap.state==='running':tg.running}></i>
 {!tool.installed?(reading?'Поиск…':tool.path?'Неизвестная версия':'Не найдено'):page==='zapret'?(states[zap.state]||'Проверка…'):tg.running?'Запущен':'Остановлен'}</small></div>
 <button aria-label="Повторить поиск" title="Повторить поиск" disabled={busy||reading} on:click={()=>refresh(true)}><RefreshCw size={17}/></button>
 </div>
 {#if page==='zapret'&&zap.installed&&zap.state==='missing'}
 <div class="commands"><button class="primary" disabled={busy} on:click={()=>act('zap-manager')}><Settings2 size={16}/>Настроить службу в service.bat</button></div>
 {:else if page==='zapret'}
 <div class="commands">
 <button class="primary" disabled={busy||!zap.installed||!['running','stopped'].includes(zap.state)} on:click={()=>act(zap.state==='running'?'zap-stop':'zap-start')}><Power size={16}/>{zap.state==='running'?'Остановить':'Запустить'}</button>
 <button disabled={busy||!zap.installed||zap.state!=='running'} on:click={()=>act('zap-restart')}><RefreshCw size={15}/>Перезапуск</button>
 </div>
 {:else}
 <div class="commands">
 {#if tg.running}
 <button disabled={!tg.managed||busy} on:click={()=>act('tg-stop')}><Power size={16}/>{confirmStop?'Подтвердить':'Остановить'}</button>
 <button class="primary" disabled={busy||!tg.configured} on:click={()=>act('tg-link')}>В Telegram<ArrowUpRight size={16}/></button>
 {:else}
 <button class="primary" disabled={busy||!tg.installed} on:click={()=>act('tg-start')}><Power size={16}/>{dirty?'Применить и запустить':'Запустить'}</button>
 {#if dirty}<button disabled={busy} on:click={()=>act('tg-save')}><Save size={16}/>Сохранить</button>{/if}
 {/if}
 </div>
 {/if}
 </section>
 <div class="detected">
 <span title={tool.path||""}>{tool.path||"Официальные релизы на GitHub"}</span>
 <button on:click={()=>act(page==="zapret"?"zap-site":"tg-site")} title="Официальный репозиторий Flowseal">Flowseal <ArrowUpRight size={14}/></button>
 </div>
 <section class="updates" aria-live="polite">
 {#if phase}
  <b><RefreshCw size={15}/>{phase}</b><div class="rail"></div>
 {:else if page==='zapret'&&zap.pending}
  <b>Zapret {zap.pending} готов к подключению</b>
  <small>Выберите стратегию в новом service.bat, затем повторите поиск. Старая служба пока остаётся выбранной.</small>
  <button class="folder" disabled={busy} on:click={()=>act('zap-new')}>Открыть новый service.bat <ArrowUpRight size={15}/></button>
 {:else if release?.newer}
  <b>{toolName} {release.version} · {(release.size/1048576).toFixed(1)} МБ</b>
  <small>{page==='zapret'?'Отдельная папка в LocalAppData. Для подключения службы выберите стратегию через service.bat.':tg.running?'Сначала остановите прокси.':tg.installed?'Заменим EXE по указанному пути. Настройки сохранятся, прежний файл останется в резервной копии.':'Установка в LocalAppData без автоматического запуска.'}</small>
  <div class="commands"><button class="primary" disabled={busy||reading||(page==='tgproxy'&&(tg.running||dirty))} on:click={()=>update(true)}><Download size={15}/>{tool.installed?'Обновить':'Скачать и установить'}</button>
  <button class="cancel" on:click={()=>release=null}>Отмена</button></div>
 {:else}
  {#if release}<small>Установлена актуальная версия</small>{/if}
  {#if !tool.installed&&tool.path}<small>Неизвестная версия. Index установит проверенную копию отдельно.</small>{/if}
  <button class="folder" class:install={!tool.installed} disabled={reading||busy} on:click={()=>update()}><Download size={16}/>{tool.installed?'Проверить обновления':'Установить '+toolName}</button>
 {/if}
 {#if dirty&&release?.newer&&page==='tgproxy'}<small>Сохраните изменения перед обновлением.</small>{/if}
 {#if releaseError}<small role="alert">{releaseError}</small>{/if}
 </section>
 {#if message||error}<p class="feedback" role="status">{message||error}</p>{/if}
 {#if page==='zapret'}
 <section class="settings">
 <div class="selected"><small>Стратегия службы</small><b>{zap.strategy||'Не выбрана'}</b></div>
 <button disabled={busy||!zap.installed} role="switch" aria-checked={!!zap.game} on:click={()=>act('zap-game')}>Игровой фильтр {zap.game?'· '+zap.game.toUpperCase():''}<span></span></button>
 <button disabled={busy||!zap.installed} role="switch" aria-checked={!!zap.updates} on:click={()=>act('zap-updates')}>Проверка обновлений<span></span></button>
 </section>
 <section class="settings">
 <button disabled={busy||!zap.installed} on:click={()=>act('zap-manager')}><Settings2 size={18}/><div>Открыть service.bat<small>Стратегии, IPSet, hosts, диагностика и тесты</small></div><ArrowUpRight size={16}/></button>
 <button disabled={!zap.path} on:click={()=>act('zap-folder')}><FolderOpen size={18}/>Папка Zapret<ArrowUpRight size={16}/></button>
 </section>
 <small>Управление службой требует подтверждения Windows.</small>
 {:else}
 {#if tg.running}<small>{tg.managed?'Для изменения настроек остановите прокси.':'Прокси запущен отдельно. Завершите его через трей, чтобы изменить настройки.'}</small>{/if}
 {#if tg.configured}
 <section class="settings">
 {#each fields as field}
 <label>{field[1]}<input type="number" disabled={!ready} min={field[2]} max={field[3]} bind:value={form[field[0]]} on:input={()=>dirty=true}/></label>
 {/each}
 {#each switches as field}
 <button role="switch" disabled={!ready} aria-checked={!!form[field[0]]} on:click={()=>{form[field[0]]=!form[field[0]];dirty=true}}>{field[1]}<span></span></button>
 {/each}
 </section>
 {/if}
 <button class="folder" disabled={!tg.configured} on:click={()=>act('tg-folder')}><FolderOpen size={16}/>Настройки и журналы<ArrowUpRight size={16}/></button>
 {/if}
 </div>
{/if}

<style>
 .net-row,.commands,.title,.net-page button,.settings label{display:flex;align-items:center;gap:8px}
 .net-row{flex:none}
 .net-row button,.commands button,.folder{background:#ffffff10;border-radius:18px;font-size:13px;height:40px;padding:0 12px;gap:9px}
 .net-row button{flex:1;justify-content:flex-start;box-shadow:inset 0 1px #ffffff12}
 .net-row button :global(svg:first-child),.title :global(svg),.settings :global(svg),.feedback{color:var(--accent)}
 .net-row i,.title button,.settings span,.settings input,.settings :global(svg:last-child){margin-left:auto}
 i{display:inline-block;width:7px;height:7px;background:#ffffff42;border-radius:50%}
 i.active{background:#88edbe;box-shadow:0 0 8px #61e7a960}
 .net-page.scroll{max-height:501px;min-height:0;display:flex;flex-direction:column;gap:9px;overflow:auto;touch-action:pan-y;padding:1px 3px 6px}
 .net-page section{padding:10px 16px;border-radius:22px}
 .net-page>small{margin:2px 6px;line-height:1.45}
 .title{padding:3px 0 10px;gap:14px}
 .title button{width:34px;height:34px;border-radius:50%;background:#ffffff10}
 .commands button{flex:1;white-space:nowrap}
 .commands .primary{background:var(--accent);color:#161620;font-weight:600}
 .settings button,.settings label{width:100%;height:39px;justify-content:flex-start;padding:0 2px;background:none;border:0;box-shadow:none;font-size:13px;text-align:left}
 .settings button:has(div){height:57px}
 .selected{padding:0 2px 10px;border-bottom:1px solid #fff2;margin-bottom:4px}
 .selected b{display:block;margin-top:3px;overflow-wrap:anywhere}
 .settings span{background:#ffffff28;border-radius:20px;width:36px;padding:3px}
 .settings span:before{display:block;content:'';height:15px;width:15px;background:white;border-radius:50%;transition:transform .23s}
 .settings [aria-checked=true] span{background:var(--accent)}
 .settings [aria-checked=true] span:before{transform:translateX(15px);background:#191623}
 .settings input{width:92px;flex:none;height:26px;background:#0003;border-radius:10px;text-align:center;padding:6px;cursor:text}
 .feedback{font-size:12px;margin:0 6px;line-height:1.45}
 .folder{flex:none}
 .updates{display:grid;gap:7px;flex:none;font-size:13px}
 .updates b{display:flex;align-items:center;gap:8px}
 .updates small{line-height:1.45;font-size:12px}
 .updates .cancel{flex:0}
 .updates .install{background:var(--accent);color:#161620;font-weight:650}
 .updates :global(svg){flex:none}
 .rail{height:3px;border-radius:4px;background:#ffffff20;overflow:hidden}
 .rail:after{content:'';display:block;width:40%;height:100%;border-radius:4px;background:var(--accent);animation:download 1.4s ease-in-out infinite alternate}
 @keyframes download{to{transform:translateX(150%)}}
 .detected{display:flex;align-items:center;gap:8px;padding:0 6px;font-size:12px}
 .detected span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;text-align:left;color:#fffb;flex:1}
 .detected button{color:var(--accent);height:24px;gap:2px}
 .net-page button[aria-label="Повторить поиск"]:disabled{animation:searching 1s linear infinite}
 @keyframes searching{to{transform:rotate(360deg)}}
</style>
