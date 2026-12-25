const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const {action:commonAction}=require('./reference-actions.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const base={perks:['engeneering'],buildings:{hut:50,field:100,workshop:1,factory:5},kittens:30,techs:catalog.techs.map(row=>row.name),resources:{catnip:1e9,wood:1e9,science:1e9}};
function villageVisible(g){return g.villageTab.visible||g.villageTab.evaluateLocks();}
function visible(g){return villageVisible(g)&&g.prestige.getPerk('engeneering').researched&&!(g.ironWill&&!g.village.getKittens());}
function diversify(g){for(const [i,k]of g.village.sim.kittens.entries()){k.rank=i%4;k.exp=(i*17)%71;k.trait=k.traits[i%k.traits.length];for(const [j,job]of g.village.jobs.entries())k.skills[job.name]=((i+3)*71+j*19)%300;}}
function assign(g,assignments){g.village.clearJobs(true);for(const [job,amount]of Object.entries(assignments))g.village.assignJob(g.village.getJob(job),amount);}
function capture(g,s){const row=new s.com.nuclearunicorn.game.village.Loadout(g);g.village.loadoutController.loadouts.push(row);return row;}
function custom(g,s,{jobs,engineers=[],leader=null,title='Custom',pinned=false}){
 const row=new s.com.nuclearunicorn.game.village.Loadout(g,true);row.title=title;row.pinned=pinned;
 row.jobs=jobs.map(([name,value])=>({name,value}));row.engineerJobs=engineers.map(([craft,value])=>({craft,value}));
 if(leader){row.leaderTrait=g.village.sim.kittens[0]?.traits.find(row=>row.name===leader.aptitude)||{name:leader.aptitude};row.leaderJob=leader.job;}
 g.village.loadoutController.loadouts.push(row);return row;
}
function perform(g,s,op){
 const [kind,arg]=typeof op==='string'?[op]:Object.entries(op)[0],rows=g.village.loadoutController.loadouts;
 if(kind==='undo'){g.undo();return true;}
 if(kind==='sell_batch'){
  const row=g.bld.get(arg.building),c=new (row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController)(g),m=c.fetchModel({building:arg.building}),before=row.val;
  if(!before)return false;c.sell({shiftKey:arg.amount==='all'},m);return row.val<before;
 }
 if(kind==='apply_loadout'){
  if(!rows[arg]||!visible(g)&&!rows[arg].pinned)return false;
  try{rows[arg].setLoadout();return true;}catch(error){if(error.name==='TypeError')return false;throw error;}
 }
 if(['create_loadout','update_loadout','rename_loadout','delete_loadout','delete_all_loadouts','pin_loadout','toggle_default_loadouts'].includes(kind)){
  if(!visible(g))return false;
  const c=new s.com.nuclearunicorn.game.ui.LoadoutButtonController(g);
  if(kind==='create_loadout'){capture(g,s);return true;}
  if(kind==='toggle_default_loadouts'){g.village.loadoutController.toggleDefaultLoadouts();return true;}
  if(kind==='delete_all_loadouts'){g.village.loadoutController.loadouts=[];return true;}
  const index=kind==='rename_loadout'?arg.index:arg;if(!rows[index])return false;
  if(kind==='update_loadout'){c.saveLoadout(rows[index]);return true;}
  if(kind==='delete_loadout'){c.deleteLoadout(rows[index]);return true;}
  if(kind==='pin_loadout'){const model=c.fetchModel({loadout:rows[index]});model.pinLink.handler.call(c);return true;}
  const title=arg.units?String.fromCharCode(...arg.units):arg.title;
  const old=g.ui.prompt;g.ui.prompt=(_title,_default,accept)=>accept(title);try{c.renameLoadout(rows[index]);}finally{g.ui.prompt=old;}return true;
 }
 return commonAction(g,s,op);
}
const definitions=[
 {name:'locked_without_engineering',setup:{...base,perks:[]},steps:[{op:'create_loadout',succeeds:false},{op:'toggle_default_loadouts',succeeds:false}]},
 {name:'hidden_iron_will_without_kittens',setup:{perks:['engeneering']},steps:[{op:'create_loadout',succeeds:false}]},
 {name:'capture_empty_and_rename_utf16',setup:base,steps:[{op:'create_loadout'},{op:{rename_loadout:{index:0,title:''}}},{op:{rename_loadout:{index:0,title:'a'.repeat(24)+'😀'}}},{op:{rename_loadout:{index:0,title:'😀'.repeat(20)}}},{op:{rename_loadout:{index:0,title:'  \t😀\n'}}},{op:{pin_loadout:0}},{op:{rename_loadout:{index:99,title:'invalid'}},succeeds:false}]},
 {name:'capture_title_uses_first_maximum',setup:base,prepare:g=>assign(g,{woodcutter:5,farmer:5}),steps:[{op:'create_loadout'},{op:{apply_loadout:0}},{op:{update_loadout:0}},{op:{apply_loadout:0}}]},
 {name:'defaults_toggle_update_and_selection',setup:base,steps:[{op:'toggle_default_loadouts'},{op:{apply_loadout:3}},{op:{pin_loadout:3}},{op:{rename_loadout:{index:3,title:'Changed default'}}},{op:{update_loadout:3}},{op:'toggle_default_loadouts'},{op:'toggle_default_loadouts'},{op:'create_loadout'},{op:{apply_loadout:9}},{op:{delete_loadout:0}},{op:{delete_loadout:8}},{op:'delete_all_loadouts'}]},
 {name:'apply_captured_leader_and_engineers',setup:{...base,upgrades:['register']},prepare:(g,s)=>{assign(g,{engineer:5,woodcutter:10,farmer:5});g.village.makeLeader(g.village.sim.kittens.find(k=>k.job==='woodcutter'));const row=capture(g,s);for(const craft of ['beam','steel','gear'])row.assignCraftJob(g.workshop.getCraft(craft),1);},steps:[{op:'create_loadout'},{op:{apply_loadout:1}},{op:{update_loadout:1}},{op:{apply_loadout:1}},{ticks:1},{ticks:10}]},
 {name:'capture_update_without_leader_keeps_preference',setup:base,prepare:(g,s)=>{assign(g,{farmer:5});g.village.makeLeader(g.village.sim.kittens.find(k=>k.job==='farmer'));capture(g,s);g.village.removeLeader();},steps:[{op:{update_loadout:0}},{op:{apply_loadout:0}}]},
 {name:'apply_without_kittens_preserves_partial_failure',setup:{...base,kittens:0},steps:[{op:'toggle_default_loadouts'},{op:{apply_loadout:0},succeeds:false}]},
 {name:'global_pinned_apply_while_iron_will_jobs_hidden',setup:{perks:['engeneering']},prepare:(g,s)=>custom(g,s,{jobs:[['woodcutter',1]],pinned:true}),steps:[{op:{apply_loadout:0}},{op:{update_loadout:0},succeeds:false}]},
 {name:'global_pinned_apply_without_perk',setup:{...base,perks:[]},prepare:(g,s)=>custom(g,s,{jobs:[['woodcutter',1],['farmer',1]],pinned:true}),steps:[{op:{apply_loadout:0}},{op:{pin_loadout:0},succeeds:false}]},
 {name:'empty_profile_keeps_worker_cache_until_tick',setup:base,prepare:(g,s)=>{assign(g,{woodcutter:10});custom(g,s,{jobs:[]});},steps:[{op:{apply_loadout:0}},{ticks:1},{ticks:10}]},
 {name:'leader_job_zero_and_absent_differ',setup:base,prepare:(g,s)=>{custom(g,s,{jobs:[['woodcutter',1],['farmer',0]],leader:{aptitude:'wise',job:'farmer'}});custom(g,s,{jobs:[['woodcutter',1]],leader:{aptitude:'wise',job:'farmer'}});},steps:[{op:{apply_loadout:0}},{op:{apply_loadout:1}}]},
 {name:'limited_engineer_leader_without_civil_service',setup:{...base,techs:['calendar','agriculture','construction','mechanization'],buildings:{...base.buildings,factory:1}},prepare:(g,s)=>custom(g,s,{jobs:[['engineer',10],['farmer',1],['woodcutter',1]],leader:{aptitude:'engineer',job:'engineer'}}),steps:[{op:{apply_loadout:0}}]},
 {name:'undo_survives_loadout_changes',setup:base,steps:[{op:'refine'},{op:'create_loadout'},{op:'toggle_default_loadouts'},{op:{apply_loadout:0}},{op:{pin_loadout:0}},{op:{delete_loadout:0}}]},
 {name:'village_stays_visible_after_selling_last_hut_before_first_kitten',setup:{perks:['engeneering'],resources:{wood:100}},steps:[{ticks:1},{op:{build_batch:{building:'hut',amount:{count:1}}}},{op:{sell_batch:{building:'hut',amount:'all'}}},{op:'create_loadout'},{op:'toggle_default_loadouts'},{op:{apply_loadout:0}}]},
 {name:'empty_imported_title_is_generated_when_updated',setup:base,prepare:(g,s)=>{assign(g,{farmer:5});custom(g,s,{jobs:[['woodcutter',1]],title:''});},steps:[{op:{update_loadout:0}}]},
 {name:'rename_preserves_original_utf16_when_confirmed_unchanged',setup:base,prepare:(g,s)=>custom(g,s,{jobs:[],title:String.fromCharCode(...Array(100).fill(0xdfff))}),steps:[{op:{rename_loadout:{index:0,units:Array(100).fill(0xdfff)}}}]},
 {name:'engineer_template_does_not_require_workshop',setup:{...base,buildings:{...base.buildings,workshop:0}},prepare:(g,s)=>custom(g,s,{jobs:[['engineer',1]],engineers:[['beam',1],['steel',1]]}),steps:[{op:{apply_loadout:0}}]},
 {name:'simultaneous_engineer_and_ambassador_limits_preserve_splice_iteration',setup:{...base,perks:['engeneering','ambassadors'],races:['lizards','nagas','sharks'],buildings:{...base.buildings,factory:1}},prepare:(g,s)=>{g.village.getJob('ambassador').unlocked=true;custom(g,s,{jobs:[['engineer',30],['ambassador',20],['woodcutter',1],['farmer',2]],leader:{aptitude:'merchant',job:'ambassador'}});},steps:[{op:{apply_loadout:0}},{op:'create_loadout'}]},
 {name:'clear_jobs_keeps_leader_undo_and_production_cache',setup:{...base,upgrades:['register']},prepare:(g,s)=>{assign(g,{engineer:5,woodcutter:10,farmer:5});g.village.makeLeader(g.village.sim.kittens.find(k=>k.job==='farmer'));const row=capture(g,s);for(const craft of ['beam','steel','gear'])row.assignCraftJob(g.workshop.getCraft(craft),1);},steps:[{op:'refine'},{op:'clear_jobs'},{op:{update_loadout:0}},{ticks:1},{ticks:10},{ticks:11},{op:{apply_loadout:0}},{op:'undo'}]},
];
for(const population of [1,2,3,8,17,60])for(let preset=0;preset<8;preset++)definitions.push({name:`default_${preset}_population_${population}`,setup:{...base,kittens:population},steps:[{op:'toggle_default_loadouts'},{op:{apply_loadout:preset}}]});
for(const anarchy of [false,true])for(const theocracy of [false,true])for(const register of [false,true])definitions.push({name:`leadership_anarchy_${anarchy}_theocracy_${theocracy}_register_${register}`,setup:{...base,challenges:anarchy?['anarchy']:[],policies:theocracy?['theocracy']:[],upgrades:register?['register']:[]},prepare:(g,s)=>custom(g,s,{jobs:[['farmer',1],['woodcutter',3],['scholar',5],['priest',1]],leader:{aptitude:'wise',job:'scholar'}}),steps:[{op:{apply_loadout:0}},{op:'create_loadout'},{op:{apply_loadout:1}},{ticks:1}]});
for(const factories of [0,1,2,5])for(const register of [false,true])definitions.push({name:`engineers_capacity_${factories}_register_${register}`,setup:{...base,buildings:{...base.buildings,factory:factories},upgrades:register?['register']:[]},prepare:(g,s)=>custom(g,s,{jobs:[['woodcutter',1],['engineer',30],['farmer',2],['scholar',1]],engineers:[['wood',1],['steel',3],['gear',1],['blueprint',1],['tMythril',1]],leader:{aptitude:'engineer',job:'engineer'}}),steps:[{op:{apply_loadout:0}},{op:'create_loadout'},{ticks:1}]});
function snapshot(g){const n=native(g);return {visible:visible(g),loadouts:n.village.loadouts,kittens:n.village.kittens,leader:n.village.leader,had_hunters:n.village.had_hunters,engineer_production:n.village.engineer_production,resources:n.resources.map(row=>({amount:row.amount,rate:row.rate,job_production:row.job_production})),ambassadors:n.diplomacy.ambassadors,achievements:n.achievements,undo_ticks:g.undoChange?.ttl||0};}
const scenarios=[];
for(const test of definitions){
 const {game:g,sandbox:s}=reference();seed(g,test.setup);diversify(g);test.prepare?.(g,s);g.village.updateResourceProduction();g.updateCaches();
 let consumed=0;s.Math.random=()=>{consumed++;return .5;};g.rand=ratio=>Math.floor(s.Math.random()*ratio);
 const scenario={name:test.name,initial:native(g),steps:[]};
 for(const step of test.steps){if(step.ticks!==undefined)for(let i=0;i<step.ticks;i++)g.tick();else assert.equal(perform(g,s,step.op),step.succeeds??true,`${test.name} ${JSON.stringify(step.op)}`);scenario.steps.push({...step,expected:snapshot(g),draws_consumed:consumed});}
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/loadouts-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} loadout scenarios ${process.argv.includes('--check')?'verified':'generated'}.`);
