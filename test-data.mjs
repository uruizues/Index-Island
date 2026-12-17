import assert from 'node:assert/strict'
import {climate} from './climate.js'
import {estimate,usd} from './pricing.js'
const batch={model:'gpt-6.3-astra',input:1000000,cached:500000,output:10000}
const cost=g=>estimate({groups:g}).total
assert.equal(cost([batch]),4.6)
assert.equal(cost([{...batch,long:true}]),9)
assert.equal(cost([{...batch,input:500000}]),.6)
assert.equal(cost([{...batch,model:'GPT-6.3-Astra-2026-12-01'}]),4.6)
assert.equal(cost([{...batch,model:'other'}]),null)
assert.equal(cost([batch,{...batch,model:'constructor'}]),null)
assert.equal(cost([{...batch,model:null}]),null)
assert.equal(cost([{...batch,long:null}]),null)
assert.equal(cost([{...batch,input:NaN}]),null)
assert.equal(cost([{...batch,input:100,cached:99,write:5}]),null)
assert.equal(cost([{...batch,model:'gpt-5.4',write:1}]),null)
assert.deepEqual(estimate({groups:[{...batch,write:100000}]}).parts,[3.2,.2,.4,1])
assert.equal(cost([{...batch,write:100000,long:true}]),9.4)
assert.equal(cost([{model:'gpt-5.4-mini',input:1000000,cached:0,output:0,long:true}]),.75)
assert.equal(cost([batch,{model:'gpt-5.4',input:1000000,cached:0,output:0}]),7.1)
assert.equal(estimate({groups:[]}),null)
assert.equal(usd(null),'-')
assert.equal(usd(NaN),'-')
assert.equal(usd(.005),'< $0.01')
assert.equal(usd(0),'$0.00')
assert.equal(climate(null).kind,'waiting')
for(const [weather_code,is_day,kind] of [[0,0,'stars'],[0,1,'sun'],[2,0,'clouds'],[45,1,'mist'],[61,1,'rain'],[71,0,'snow'],[85,1,'snow'],[95,1,'storm']]){
 const result=climate({weather_code,is_day})
 assert.equal(result.kind,kind)
 assert.equal(result.day,Boolean(is_day))
}
console.log('Cost and weather rules OK')
