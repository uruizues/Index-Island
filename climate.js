const wmoCodes=new Set([0,1,2,3,45,48,51,53,55,56,57,61,63,65,66,67,71,73,75,77,80,81,82,85,86,95,96,99])
export function climate(current){
 const raw=current?.weather_code
 const code=raw!==null&&raw!==undefined&&raw!==''&&wmoCodes.has(Number(raw))?Number(raw):null
 const day=current?.is_day==null||Number(current.is_day)===1
 const kind=code==null?'waiting':code<2?(day?'sun':'stars'):code<4?'clouds':code<50?'mist':code>=95?'storm':(code>=71&&code<=77)||code===85||code===86?'snow':'rain'
 const colors={
  waiting:'#c1d5e7',sun:'#ffd693',stars:'#bdc3ff',clouds:'#cde0f9',mist:'#c1e0d9',
  storm:'#d5b9ff',snow:'#adeaff',rain:'#94d7ff'
 }
 return {kind,day,tint:colors[kind]}
}
