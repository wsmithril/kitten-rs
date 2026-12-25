const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const key='com.nuclearunicorn.kittengame.savedata',savedAt=1798070400000;
function watch(g){
 for(const row of g.bld.buildingsData){
  row._interopConversion=1;
  if(typeof row.calculateEffects==='function'){const calculate=row.calculateEffects;row.calculateEffects=function(){const value=calculate.apply(this,arguments);row._interopConversion=1;return value;};}
  if(typeof row.action==='function'){const action=row.action;row.action=function(){const value=action.apply(this,arguments);if(typeof value==='number'&&value>=0&&value<=1)row._interopConversion=value;return value;};}
 }
}
function snapshot(g){const state=native(g);for(let i=0;i<state.buildings.length;i++)state.buildings[i].conversion=g.bld.get(catalog.buildings[i].name)._interopConversion??1;return state;}
function load(json,now){const context=reference();watch(context.game);context.sandbox.dojo.Deferred=class{callback(value){this.value=value;}};context.game.ui.confirm=()=>undefined;context.sandbox.Date.now=()=>now;context.sandbox.LCstorage[key]=json;assert.equal(context.game.load(),true);assert.equal(context.game.currentSaveIsBroken,false);return context;}
if(process.argv[2]==='--load'){
 const input=fs.readFileSync(0,'utf8'),now=Number(process.argv[3]);
 console.log(JSON.stringify(snapshot(load(input,now).game)));process.exit(0);
}
function exactKitten(kitten){return {name:kitten.name,surname:kitten.surname,age:kitten.age,trait:{name:kitten.trait.name},skills:{...kitten.skills},exp:kitten.exp||0,job:kitten.job||null,engineerSpeciality:kitten.engineerSpeciality||null,rank:kitten.rank||0,isLeader:!!kitten.isLeader,favorite:!!kitten.favorite,color:kitten.color||0,variety:kitten.variety||0,rarity:kitten.rarity||0};}
const resources=Object.fromEntries(catalog.resources.map((row,index)=>[row.name,1000+index*.25]));
const base={buildings:{field:100,hut:3,library:2,workshop:2,factory:2},kittens:3,techs:['calendar','agriculture','archery','civil','mechanization'],jobs:{woodcutter:1,engineer:2},resources:{...resources,catnip:5000},calendar:{year:123,season:2,day:23.4}};
const definitions=[
 {name:'default'},
 {name:'population',setup:base,prepare:g=>{g.village.makeLeader(g.village.sim.kittens[0]);g.village.sim.kittens[0].favorite=true;g.village.sim.kittens[0].skills.woodcutter=123.45678;g.village.sim.kittens[0].exp=123.45678;for(const kitten of g.village.sim.kittens.filter(cat=>cat.job==='engineer'))kitten.engineerSpeciality='beam';Object.assign(g.workshop.getCraft('beam'),{value:2,progress:.54321});g.village.updateResourceProduction();}},
 {name:'population_legacy',setup:base,prepare:g=>{for(const cat of g.village.sim.kittens)cat.seed=null;},modify:data=>{data.village.kittens=data.village.kittens.map(row=>{row.skills={woodcutter:9.876};row.trait={name:'scientist'};row.name='Custom';row.surname='Unicode 😸';row.age=42;if(typeof row.job==='number')row.job=catalog.jobs[row.job].name;delete row.ssn;delete row.seed;return row;});}},
 {name:'pop_compressed_legacy',setup:base,prepare:g=>{for(const cat of g.village.sim.kittens)cat.seed=null;}},
 {name:'all_research',setup:{...base,techs:catalog.techs.map(row=>row.name),upgrades:catalog.upgrades.map(row=>row.name),perks:catalog.perks.map(row=>row.name)}},
 {name:'all_buildings',setup:{buildings:Object.fromEntries(catalog.buildings.map(row=>[row.name,2])),techs:catalog.techs.map(row=>row.name),resources}},
 {name:'policies_and_religion',setup:{...base,policies:['authocracy','radicalXenophobia'],ziggurat:{blackPyramid:2,marker:3,skyPalace:2},religion_upgrades:{apocripha:2,solarRevolution:1,transcendence:1},transcendence:{mausoleum:2,blackLibrary:3,holyGenocide:2},religion:{faith:1234567,faithRatio:12345,transcendenceTier:20,corruption:.7},pacts:{pactOfCleansing:2},debt:2.5}},
 {name:'space_and_time',setup:{...base,techs:catalog.techs.map(row=>row.name),upgrades:['chronoforge'],resources},prepare:g=>{for(const p of g.space.planets){p.unlocked=p.reached=true;for(const b of p.buildings)Object.assign(b,{val:2,on:1,unlocked:!['navigationRelay','spaceShuttle'].includes(b.name)});}for(const c of g.time.chronoforgeUpgrades)Object.assign(c,{val:2,on:1,unlocked:true});Object.assign(g.time.getCFU('blastFurnace'),{heat:345.6,isAutomationEnabled:true});Object.assign(g.time.getCFU('controlledDelay'),{delayTicks:3});g.time.heat=123.4;g.time.testShatter=1;g.time.getCFU('temporalAccelerator').isAutomationEnabled=true;g.time.isAccelerated=true;g.calculateAllEffects();}},
 {name:'flux_load_gain',setup:{techs:['calendar'],upgrades:['chronoforge'],resources:{temporalFlux:0}},now:savedAt+600000,prepare:g=>{Object.assign(g.time.getCFU('temporalAccelerator'),{val:20,on:0});}},
 {name:'reserves',setup:base,prepare:g=>{g.village.sim.addKitten();const cat=g.village.sim.kittens.pop();delete cat.job;delete cat.engineerSpeciality;g.challenges.reserves.reserveKittens=[cat];g.challenges.reserves.reserveResources={wood:123,beam:23,void:9};g.challenges.reserves.reserveCryochambers=7;}},
 {name:'challenges',setup:{...base,challenges:['winterIsComing','anarchy'],challenge_completions:{'1000Years':3,energy:2}},prepare:g=>{g.challenges.getChallenge('atheism').pending=true;}},
 {name:'market_and_options',setup:base,prepare:g=>{g.isCMBREnabled=true;Object.assign(g.opts,{disableCMBR:false,hodl:false,IWSmelter:false,noConfirm:true,enableRedshift:true,enableRedshiftGflops:true});g.server.bcoinPrice=12345;}},
];
definitions.push({name:'negative_cryo_reload',setup:{techs:['calendar'],upgrades:['chronoforge'],resources:{temporalFlux:10000,timeCrystal:1000,void:5000}},prepare:(g,s)=>{Object.assign(g.time.getVSU('usedCryochambers'),{val:3,on:3,unlocked:true});const c=new s.classes.ui.time.FixCryochamberBtnController(g);c.buyItem(c.fetchModel({}),{shiftKey:true});g.undo();g.tick();g.tick();}});
definitions.push({name:'negative_used_and_reserves',setup:base,prepare:g=>{g.challenges.reserves.reserveResources={wood:10};g.challenges.reserves.reserveCryochambers=-3;g.challenges.reserves.addReserves();g.challenges.reserves.reserveResources={beam:5};g.challenges.reserves.reserveCryochambers=-2;}});
definitions.push({name:'cosmic_radiation_suppressed',setup:base,prepare:g=>{g.isCMBREnabled=true;g.opts.disableCMBR=true;}});
definitions.push({name:'all_queue_sources',setup:base,prepare:g=>{g.time.queue.queueItems=[['buildings','field'],['tech','architecture'],['upgrades','advancedRefinement'],['policies','liberty'],['embassies','lizards'],['religion','solarchant'],['zebraUpgrades','darkRevolution'],['spaceMission','orbitalLaunch'],['spaceBuilding','sattelite'],['zigguratUpgrades','unicornTomb'],['transcendenceUpgrades','blackObelisk'],['chronoforge','temporalBattery'],['voidSpace','cryochambers']].map(([type,name])=>({type,name,value:1}));}});
definitions.push({name:'loadout_capture',setup:base,prepare:(g,s)=>{g.village.makeLeader(g.village.sim.kittens[0]);for(const cat of g.village.sim.kittens.filter(cat=>cat.job==='engineer'))cat.engineerSpeciality='beam';g.workshop.getCraft('beam').value=2;g.village.updateResourceProduction();const entry=new s.com.nuclearunicorn.game.village.Loadout(g);entry.pinned=true;entry.lastSelected=true;g.village.loadoutController.loadouts.push(entry);}});
definitions.push({name:'loadout_defaults',setup:base,prepare:g=>{g.render=()=>{};g.village.loadoutController.toggleDefaultLoadouts();}});
definitions.push({name:'loadout_lone_surrogate',setup:base,prepare:(g,s)=>{g.render=()=>{};const entry=new s.com.nuclearunicorn.game.village.Loadout(g);g.village.loadoutController.loadouts.push(entry);g.ui.prompt=(_title,_value,yes)=>yes('a'.repeat(24)+'😸');entry.renameLoadout();}});
definitions.push({name:'loadout_sparse_order',setup:base,modify:data=>{data.village.loadouts=[{title:'Sparse ordered template',jobs:{8:{name:'ambassador',value:3},1:{name:'woodcutter',value:1},4:{name:'scholar',value:2}},engineerJobs:{7:{craft:'beam',value:4},2:{craft:'wood',value:1}},pinned:true,isDefault:false,lastSelected:true}];}});
definitions.push({name:'loadout_literal_controls',setup:base,prepare:(g,s)=>{const entry=new s.com.nuclearunicorn.game.village.Loadout(g);entry.title='\"\\\n'+String.fromCharCode(0,0xdc00,0xd800)+'猫😸';g.village.loadoutController.loadouts.push(entry);}});
definitions.push({name:'all_kitten_skills',setup:{...base,buildings:{...base.buildings,hut:10,mine:1},kittens:9,techs:catalog.techs.map(row=>row.name),races:catalog.races.map(row=>row.name),jobs:Object.fromEntries(catalog.jobs.map(row=>[row.name,1]))},prepare:g=>{for(const [index,cat]of g.village.sim.kittens.entries()){cat.skills=Object.fromEntries(g.village.jobNames.map((job,j)=>[job,100*j+index+.45678]));cat.exp=Object.values(cat.skills).reduce((a,b)=>a+b,0);}g.village.updateResourceProduction();g.updateCaches();}});
definitions.push({name:'uniform_kitten_skills',setup:base,prepare:g=>{for(const cat of g.village.sim.kittens){cat.skills=Object.fromEntries(g.village.jobNames.map(job=>[job,123.456]));cat.exp=1111.234;}g.village.updateResourceProduction();g.updateCaches();}});
const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();watch(g);seed(g,test.setup);test.prepare?.(g,s);
 const initial=snapshot(g),data=g.save();test.modify?.(data);
 const json=JSON.stringify(data),now=test.now||savedAt,context=load(json,now);
 const expected=snapshot(context.game),steps=[];
 for(const ticks of [1,11]){for(let i=0;i<ticks;i++)context.game.tick();steps.push({ticks,expected:snapshot(context.game)});}
 const exact=JSON.parse(json);if(!test.modify){exact.village.kittens=g.village.sim.kittens.map(exactKitten);exact.challenges.reserves.reserveKittens=g.challenges.reserves.reserveKittens.map(exactKitten);}
 scenarios.push({name:test.name,initial,json,base64:s.LZString.compressToBase64(json),utf16:s.LZString.compressToUTF16(json),now_ms:now,export_now_ms:savedAt,expected,expected_export:snapshot(load(JSON.stringify(exact),savedAt).game),steps,check_export:!test.modify});
}
const vectors=['','{}','{"unicode":"😸 猫 café","repeated":"abcabcabcabc"}',JSON.stringify({long:'ab猫'.repeat(5000)})].map(text=>{const {sandbox:s}=reference();return{text,base64:s.LZString.compressToBase64(text),utf16:s.LZString.compressToUTF16(text)};});
const file=path.join(root,'crates/kitten-core/tests/fixtures/interop-alpha-r3.json'),output=JSON.stringify({vectors,scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),output);else fs.writeFileSync(file,output);
console.log(`${scenarios.length} web save round trips and ${vectors.length} LZ vectors ${process.argv.includes('--check')?'verified':'generated'}.`);
