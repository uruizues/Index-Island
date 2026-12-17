// Standard API text prices (USD per 1M tokens), not Codex subscription charges.
// https://developers.openai.com/api/docs/pricing
// https://developers.openai.com/api/docs/models/gpt-6.3-astra (Standard 30-minute cache writes)
const prices=new Map([
 ['gpt-6.3-astra',{short:[8,.4,40,10],long:[16,.8,60,20]}],
 ['gpt-6.2-sol',{short:[2,.1,10,2.5],long:[4,.2,15,5]}],
 ['gpt-6.1-terra',{short:[1,.05,5,1.25],long:[2,.1,7.5,2.5]}],
 ['gpt-5.5',{short:[5,.5,30],long:[10,1,45]}],
 ['gpt-5.4-mini',{short:[.75,.075,4.5]}],
 ['gpt-5.4',{short:[2.5,.25,15],long:[5,.5,22.5]}],
 ['gpt-5.3-codex',{short:[1.75,.175,14]}]
])
const count=n=>Number.isSafeInteger(n)&&n>=0
const canonical=model=>typeof model==='string'&&/^[a-z0-9][a-z0-9._-]{0,79}$/i.test(model.trim())
 ?model.trim().toLowerCase().replace(/-\d{4}-\d{2}-\d{2}$/,''):''
export const usd=n=>!Number.isFinite(n)||n<0?'-':n>0&&n<.01?'< $0.01':'$'+n.toFixed(2)
export function estimate(tokens){
 if(!Array.isArray(tokens?.groups)||!tokens.groups.length)return null
 const parts=[0,0,0,0], models=new Set()
 let unknown=false
 for(const g of tokens.groups){
  const id=canonical(g?.model)
  models.add(id||'Неизвестная модель')
  const row=prices.get(id), write=g?.write??0
  if(!row||!count(g.input)||!count(g.cached)||!count(g.output)||!count(write)||
     g.cached+write>g.input||(g.long===null&&row.long)){
   unknown=true
   continue
  }
  const [input,cache,output,writeRate]=(g.long===true&&row.long)||row.short
  if(write>0&&writeRate==null){unknown=true;continue}
  parts[0]+=(g.input-g.cached-write)*input
  parts[1]+=g.cached*cache
  parts[2]+=g.output*output
  parts[3]+=write*(writeRate??0)
 }
 return {models:[...models].join(', '),total:unknown?null:parts.reduce((a,b)=>a+b,0)/1e6,parts:parts.map(n=>unknown?null:n/1e6)}
}
