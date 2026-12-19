<script>
 export let theme
 export let animate
 export let visible=true
 // Stable phases keep particles in place as the capsule changes size.
 const motes = Array.from({length:18},(_,i)=>({
   x:(i*37+7)%100, y:(i*53+13)%100, duration:6+(i*7%11)*.68,
   phase:-((i*3.71)%12), size:3+(i*7%5), drift:i%2?1:-1
 }))
</script>

<div class="glass" aria-hidden="true">
 {#key theme}
 <div class="scene" class:still={!animate} class:sleeping={!visible} data-scene={theme}>
  {#if theme===11}
   <div class="cosmos">
    {#each motes as m,i}
     <span style:left={m.x+'%'} style:top={m.y+'%'} style:animation-delay={m.phase+'s'} style:opacity={i%3?.55:.9}></span>
    {/each}
    <div class="singularity">
     <div class="orbit"><div class="plasma"></div></div>
     <div class="shadow"></div>
     <div class="orbit near"><div class="plasma"></div></div>
    </div>
   </div>
  {:else}
  <div class="light"></div>
  <div class="detail-light"></div>
  {#each motes as m,i}
   <i style:--x={m.x+'%'} style:--y={m.y+'%'} style:--d={m.duration+'s'} style:--delay={m.phase+'s'} style:--size={m.size+'px'} style:--sign={m.drift}></i>
  {/each}
  {/if}
 </div>
 {/key}
</div>

<style>
 .glass{overflow:hidden;pointer-events:none;container-type:size}
 .scene,.light,.detail-light,.scene i{position:absolute;pointer-events:none}
 .scene{inset:0;animation:arrive .48s ease-out;mask-image:linear-gradient(to right,#000,#0007 32%,#0007 68%,#000)}
 .light,.detail-light{inset:0}
 .scene i{left:var(--x);top:var(--y);width:var(--size);height:var(--size);border-radius:50%;background:var(--accent);opacity:.5}
 .scene i:nth-child(3n){scale:.65}
 .scene i:nth-child(even){scale:.78}
 .scene i:nth-child(4n){opacity:.28}
 @keyframes arrive{from{opacity:0}}
 @keyframes sway{from{transform:translate(-14%,8%) scale(1.34)}to{transform:translate(14%,-8%) scale(1.34)}}
 @keyframes roll{to{transform:rotate(360deg)}}
 @keyframes shimmer{0%,100%{opacity:.12;transform:scale(.6)}50%{opacity:.66;transform:scale(1.1)}}
 @keyframes fall{
  0%{transform:translate(0,-12px) rotate(0);opacity:0}
  12%{opacity:.65}
  45%{transform:translate(calc(22px * var(--sign)),45cqh) rotate(145deg)}
  86%{opacity:.44}
  100%{transform:translate(calc(-16px * var(--sign)),calc(100cqh + 14px)) rotate(330deg);opacity:0}
 }
 /* Index — colour sampled from the artwork. */
 [data-scene="0"] .light{inset:-25%;background:radial-gradient(ellipse at 42% 25%,color-mix(in srgb,var(--accent) 38%,transparent),transparent 56%);animation:sway 7s ease-in-out infinite alternate}
 [data-scene="0"] .detail-light{background:radial-gradient(ellipse at 78% 102%,#93b8ff55,transparent 58%);animation:sway 8s ease-in-out infinite alternate-reverse}
 [data-scene="0"] i{width:2px;height:2px;animation:shimmer var(--d) var(--delay) ease-in-out infinite}
 /* Spring — two kinds of petals, drifting from the canopy. */
 [data-scene="1"] .light{background:radial-gradient(ellipse at 20% 5%,#77f1a86b,transparent 49%),radial-gradient(ellipse at 85% 78%,#ff92ba66,transparent 45%);animation:sway 7s infinite alternate}
 [data-scene="1"] i,[data-scene="3"] i,[data-scene="4"] i{top:0;animation:fall var(--d) var(--delay) linear infinite}
 [data-scene="1"] i{border-radius:90% 15% 80% 30%;height:calc(var(--size) * 1.65);background:linear-gradient(45deg,#ff82b4,#fff1ed)}
 [data-scene="1"] i:nth-child(3n){background:#b3ffc0}
 /* Summer — revolving sunlight and floating sparks. */
 [data-scene="2"] .light{inset:auto;left:86%;top:12%;width:180cqmax;aspect-ratio:1;translate:-50% -50%;background:repeating-conic-gradient(#ffda811c 0 5deg,transparent 9deg 23deg);animation:roll 50s infinite linear}
 [data-scene="2"] .detail-light{background:radial-gradient(ellipse at 88% 14%,#ffbd4f99,transparent 42%);animation:sway 6s ease-in-out infinite alternate}
 [data-scene="2"] i{width:3px;height:3px;box-shadow:0 0 7px 2px #ffc76899;animation:shimmer calc(var(--d)*.5) var(--delay) infinite}
 /* Autumn — copper leaves in a crosswind. */
 [data-scene="3"] .light{background:radial-gradient(ellipse at 30% 60%,#e46e2366,transparent 52%);animation:sway 5s infinite alternate-reverse}
 [data-scene="3"] i{width:calc(var(--size)*1.8);height:calc(var(--size)*1.9);background:linear-gradient(105deg,#ffa22c 50%,#cf5521 51%);border-radius:0;clip-path:polygon(50% 0,65% 35%,97% 23%,80% 61%,100% 65%,55% 83%,49% 100%,45% 83%,0 65%,20% 60%,5% 22%,36% 35%)}
 [data-scene="3"] i:nth-child(odd){background:#ffd087;animation-direction:reverse;animation-name:gust}
 @keyframes gust{from{transform:translate(10cqw,110cqh) rotate(540deg);opacity:0}35%,70%{opacity:.65}to{transform:translate(-32cqw,-12px) rotate(0);opacity:0}}
 /* Winter — aurora behind snow. */
 [data-scene="4"] .light{inset:-8%;background:radial-gradient(ellipse at 30% 20%,#69ffdc88,transparent 45%),radial-gradient(ellipse at 80% 86%,#918eff88,transparent 48%);animation:sway 6s infinite alternate ease-in-out}
 [data-scene="4"] i{background:#ffffff;width:calc(var(--size)*.65);height:calc(var(--size)*.65);box-shadow:0 0 4px #bceeffaa}
 [data-scene="4"] i:nth-child(4n){scale:1.55;clip-path:polygon(40% 0,60% 0,60% 36%,94% 20%,100% 39%,68% 50%,100% 67%,90% 82%,60% 64%,60% 100%,40% 100%,40% 64%,10% 82%,0 67%,32% 50%,0 39%,6% 20%,40% 36%)}
 /* Optional style packs: embers, atlas, resonance, prism, radar. */
 @keyframes sweep{0%{transform:translateX(-20cqw);opacity:0}20%,75%{opacity:.8}100%{transform:translateX(130cqw);opacity:0}}
 @keyframes lift{from{transform:translate(0,8px);opacity:0}25%{opacity:.7}to{transform:translate(calc(20px * var(--sign)),-105cqh);opacity:0}}
 [data-scene="6"] .light{width:32%;background:linear-gradient(115deg,transparent 25%,#ffcb7040 46%,#ffdc8a66 48%,transparent 50%,#ffbe5e33 52%,transparent 73%);animation:sweep 7s ease-in-out infinite}
 [data-scene="6"] i{width:2px;height:var(--size);top:100%;background:#ffbb5d;box-shadow:0 0 6px #ff5a00;animation:lift calc(var(--d)*.72) var(--delay) linear infinite}
 [data-scene="7"] .light{background:repeating-linear-gradient(0deg,#ffecbd30 0 1px,transparent 1px 25px);inset:-25px 0;animation:lines 6s linear infinite}
 @keyframes lines{to{transform:translateY(-25px)}}
 [data-scene="7"] i{border-radius:0;clip-path:polygon(50% 0,60% 40%,100% 50%,60% 60%,50% 100%,40% 60%,0 50%,40% 40%);width:calc(var(--size)*2);height:calc(var(--size)*2);animation:shimmer calc(var(--d)*.55) var(--delay) ease-in-out infinite}
 [data-scene="8"] .light{background:radial-gradient(ellipse at 80% 58%,#bc67ff70,transparent 55%);animation:sway 4.5s ease-in-out infinite alternate}
 [data-scene="8"] i{top:30%;left:85%;width:95cqw;height:95cqw;translate:-50% -50%;background:none;border:2px solid #e8afff80;animation:ripple 7s linear infinite;scale:1}
 [data-scene="8"] i:nth-of-type(2){animation-delay:-1.75s}
 [data-scene="8"] i:nth-of-type(3){animation-delay:-3.5s}
 [data-scene="8"] i:nth-of-type(4){animation-delay:-5.25s}
 [data-scene="8"] i:nth-of-type(n+5){display:none}
 @keyframes ripple{0%{opacity:0;transform:scale(.03)}17%{opacity:.65}100%{opacity:0;transform:scale(1.75)}}
 [data-scene="9"] .light,[data-scene="9"] .detail-light{inset:-18%;background:radial-gradient(ellipse at 25% 35%,#ff619980,transparent 46%);animation:sway 6s infinite alternate ease-in-out}
 [data-scene="9"] .detail-light{background:radial-gradient(ellipse at 70% 65%,#4fffee70,transparent 45%);animation-direction:alternate-reverse}
 [data-scene="9"] i{background:#ffcc78;animation:paint var(--d) var(--delay) infinite alternate ease-in-out}
 [data-scene="9"] i:nth-child(3n){background:#61ffe6}
 [data-scene="9"] i:nth-child(even){background:#ffabdc}
 @keyframes paint{to{transform:translate(calc(28px * var(--sign)),10cqh) scale(1.6);opacity:.12}}
 [data-scene="10"] .light{width:18%;background:linear-gradient(90deg,transparent,#52ffce35 95%,#97ffe880 98%,transparent);animation:sweep 6s linear infinite}
 [data-scene="10"] i{height:1px;width:calc(var(--size)*4);border-radius:0;animation:trace var(--d) var(--delay) steps(14) infinite}
 @keyframes trace{0%,60%,100%{opacity:0}65%,85%{opacity:.68}95%{transform:translateX(45px)}}
 [data-scene="sun"] .light{width:160cqmax;aspect-ratio:1;inset:auto;left:77%;top:10%;translate:-50% -50%;background:repeating-conic-gradient(#ffeb992b 0 6deg,transparent 11deg 26deg);animation:roll 55s linear infinite}
 [data-scene="sun"] .detail-light{background:radial-gradient(ellipse at 75% 12%,#ffb25faa,transparent 52%);animation:sway 9s infinite alternate}
 [data-scene="stars"] i,[data-scene="sun"] i,[data-scene="waiting"] i{width:2px;height:2px;box-shadow:0 0 5px var(--accent);animation:shimmer var(--d) var(--delay) ease-in-out infinite}
 [data-scene="stars"] .light{background:radial-gradient(ellipse at 30% 0%,#8c65ff88,transparent 55%);animation:sway 9s infinite alternate}
 [data-scene="clouds"] i,[data-scene="mist"] i{display:none}
 [data-scene="clouds"] .light,[data-scene="clouds"] .detail-light,[data-scene="mist"] .light,[data-scene="mist"] .detail-light{background:radial-gradient(ellipse at 20% 20%,#fff5,transparent 46%),radial-gradient(ellipse at 76% 74%,#c2d7ff44,transparent 48%);animation:sway 8s ease-in-out infinite alternate}
 [data-scene="clouds"] .detail-light,[data-scene="mist"] .detail-light{animation-direction:alternate-reverse;animation-duration:12s;opacity:.65}
 [data-scene="mist"] .detail-light{background:repeating-linear-gradient(3deg,#d9ffff1a,transparent 25px,#d9ffff1a 53px)}
 [data-scene="snow"] i{top:0;width:4px;height:4px;background:white;box-shadow:0 0 4px #fff8;animation:fall var(--d) var(--delay) linear infinite}
 [data-scene="rain"] i,[data-scene="storm"] i{width:1.5px;height:clamp(7px,4cqh,20px);top:0;background:linear-gradient(transparent,#c4ecff);animation:rainfall calc(var(--d)*.145) linear var(--delay) infinite}
 @keyframes rainfall{from{transform:translate(24px,-22px) rotate(12deg)}to{transform:translate(-12cqh,104cqh) rotate(12deg)}}
 [data-scene="storm"] .light{background:radial-gradient(ellipse at 80% 6%,#cebdfb80,transparent 60%);animation:storm 7s ease-in-out infinite}
 @keyframes storm{0%,55%,80%,100%{opacity:.08}64%{opacity:.9}}
 @container (max-height:140px){
  .scene{mask-image:linear-gradient(#000,#0008 40%,#0008 60%,#000)}
  .scene i:nth-of-type(n+12){display:none}
  .scene[data-scene="8"] i{animation-duration:7s}
  .scene i{animation-duration:calc(var(--d)*.65)}
  .scene[data-scene="rain"] i,.scene[data-scene="storm"] i{animation-duration:calc(var(--d)*.09)}
 }
 .scene.still{animation:none}
 .scene.still,.scene.still *,.scene.sleeping,.scene.sleeping *{animation-play-state:paused!important}

 .scene[data-scene="11"]{mask-image:none}
 .cosmos{position:absolute;inset:0;background:radial-gradient(ellipse at 42% 5%,#af51232e,transparent 46%),radial-gradient(ellipse at 94% 80%,#5054c733,transparent 58%)}
 .cosmos span{position:absolute;width:1.5px;height:1.5px;background:#ffeddb;border-radius:50%;box-shadow:0 0 4px #ffbd96,19px 16px #b4bbff99,-31px 43px #ffffff90,52px -25px #e1bcff70;animation:twinkle 4s ease-in-out infinite alternate}
 .singularity{position:absolute;left:var(--orbit-x,45%);top:43px;width:var(--orbit-size,54px);aspect-ratio:1;transform:translate(-50%,-50%) rotate(-13deg);border-radius:50%;background:#030209;box-shadow:0 0 7px #fff3bd,0 0 18px #ff9a49,0 0 50px #c34a2999,0 0 85px #795de280}
 .shadow,.orbit,.plasma{position:absolute;border-radius:50%}
 .shadow{inset:2%;background:#04030a;box-shadow:0 0 2px 1px #fff4d5,0 0 5px 2px #ffa861,inset 0 2px 4px #ff854580}
 .shadow:before{content:'';position:absolute;inset:-10%;border-radius:50%;border-top:2px solid #fff4b6;border-bottom:1px solid #ca7142;box-shadow:0 -4px 6px #ff792b99}
 .orbit{inset:-103%;transform:scaleY(.138)}
 .near{clip-path:inset(48% 0 0)}
 .plasma{inset:0;background:repeating-radial-gradient(circle closest-side,transparent 0 3%,#ffe4b944 4%,transparent 6%),conic-gradient(#f57939,#fff5c3 14%,#ffb361 23%,#a42b12 34%,#ffde99 44%,#fff5cd 49%,#e2643a 59%,#ffc26d 77%,#fff9d8 88%,#f57939);mask-image:radial-gradient(closest-side,transparent 15%,#000 21% 40%,#0007 64%,#0004 80%,transparent);animation:accrete 9s linear infinite}
 @keyframes accrete{to{transform:rotate(1turn)}}
 @keyframes twinkle{to{opacity:.17;transform:translate(3px,2px)}}
 @container (max-height:240px){
  .singularity{left:52%;top:49%;width:clamp(35px,90cqh,65px);opacity:.46}
 }
</style>
