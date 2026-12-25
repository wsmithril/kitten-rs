const {reference,root}=require('./reference.cjs');
const {native,seed,catalog}=require('./reference-state.cjs');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const clean=effects=>Object.fromEntries(Object.entries(effects||{}).map(([key,value])=>[key,Number.isFinite(value)?value:0]));
const contexts=[
 {name:'empty'},
 {name:'owned_one',count:1},
 {name:'owned_many',count:100},
 {name:'owned_disabled',count:10,active:0},
 {name:'solar_satellites_force_on',count:10,active:0,setup:{upgrades:['solarSatellites']}},
 {name:'moon_base_and_storage_upgrades',count:25,setup:{buildings:{aiCore:10},upgrades:['solarSatellites','amBases','aiBases','spaceManufacturing','orbitalGeodesy'],transcendence:{blackLibrary:4},religion:{transcendenceTier:10}}},
 {name:'dark_future_start',count:3,setup:{calendar:{year:40000}}},
 {name:'dark_future_energy',count:3,setup:{calendar:{year:100000}}},
 {name:'black_sky_initial',count:10,setup:{challenges:['blackSky']}},
 {name:'black_sky_repeated',count:10,setup:{buildings:{hut:1},challenges:['blackSky'],challenge_completions:{blackSky:25}}},
 {name:'black_sky_iron_will',count:10,setup:{challenges:['blackSky'],challenge_completions:{blackSky:25},upgrades:['solarSatellites']}},
 {name:'rocket_science_queue',setup:{techs:['rocketry']}},
 {name:'energy_shortage',count:5,prepare:g=>{g.resPool.energyCons=100;g.resPool.energyProd=30;}},
 {name:'energy_shortage_after_challenge',count:5,setup:{challenge_completions:{energy:1}},prepare:g=>{g.resPool.energyCons=100;g.resPool.energyProd=30;}},
 {name:'entangler_properties_without_buildings',prepare:g=>{Object.assign(g.space.getBuilding('entangler').effects,{hashrate:10000,hashRateLevel:4,nextHashLevelAt:10485.76,hrProgress:.95367431640625});}},
];
for(let cycle=0;cycle<10;cycle++)contexts.push({name:`numerology_cycle_${cycle}`,count:10,setup:{calendar:{cycle},perks:['numerology'],upgrades:['solarSatellites']}});
const scenarios=[];
for(const context of contexts){
 const{game:g}=reference();
 for(const row of catalog.space){Object.assign(g.space.getBuilding(row.name),{val:context.count||0,on:context.active??context.count??0});}
 seed(g,context.setup);context.prepare?.(g);
 const scenario={name:context.name,initial:native(g),expected:[]};
 for(const {name}of catalog.space){
  const row=g.space.getBuilding(name),callback=row.calculateEffects||row.updateEffects;
  if(callback){callback(row,g);g.calendar.cycleEffectsBasics(row.effects,row.name);}
  const provider=g.space.meta.find(meta=>meta.meta.includes(row)).provider;
  scenario.expected.push({building:name,effects:clean(row.effects),active:row.on,sources:native(g).queue.sources,
   contributions:clean(Object.fromEntries(Object.keys(row.effects||{}).map(key=>[key,provider.getEffect(row,key)])))});
 }
 for(const planet of g.space.planets)planet.calculateEffects?.(planet,g);
 scenario.sources=native(g).queue.sources;
 scenarios.push(scenario);
}
const file=path.join(root,'crates/kitten-core/tests/fixtures/space-alpha-r3.json'),data=JSON.stringify({scenarios},null,2)+'\n';
if(process.argv.includes('--check'))assert.equal(fs.readFileSync(file,'utf8'),data);else fs.writeFileSync(file,data);
console.log(`${scenarios.length} Space contexts / ${scenarios.length*catalog.space.length} effect and provider queries ${process.argv.includes('--check')?'verified':'generated'}.`);
