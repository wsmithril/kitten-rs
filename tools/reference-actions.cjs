function action(g, s, specification) {
  const [kind, id] = typeof specification === "string" ? [specification] : Object.entries(specification)[0];
  switch (kind) {
    case 'clear_jobs':
      if(!g.villageTab.visible||g.ironWill&&!g.village.getKittens())return false;
      g.village.clearJobs(true);return true;
    case 'toggle_challenge': {
      const row=g.challenges.getChallenge(id);
      if(id==='ironWill'||!row.unlocked||!g.prestige.getPerk('adjustmentBureau').researched)return false;
      row.pending=!row.pending;return true;
    }
    case 'claim_reserves':
      if(g.challenges.anyChallengeActive()||g.ironWill||!g.challenges.reserves.reservesExist())return false;
      g.challenges.reserves.addReserves();return true;
    case 'burn_paragon':
      if(g.resPool.get('paragon').value<=0)return false;
      g.doDiscardParagon();return true;
    case 'praise':
      if(!g.religionTab.visible||g.challenges.isActive('atheism'))return false;
      g.religion.praise();return true;
    case 'adore':
      if(!g.religionTab.visible||g.challenges.isActive('atheism')||!g.religion.getRU('apocripha').on)return false;
      g.religion.resetFaith(1.01,false);return true;
    case 'transcend': {
      const r=g.religion;if(!r.getRU('transcendence').on||g.challenges.isActive('atheism')||!Number.isFinite(r._getTranscendNextPrice()))return false;
      let accept;const confirm=g.ui.confirm;g.ui.confirm=(_title,_text,yes)=>{accept=yes;};
      try {r.transcend();for(const row of r.transcendenceUpgrades)if((!row.evaluateLocks||row.evaluateLocks(g))&&r.transcendenceTier>=row.tier)row.unlocked=true;}
      finally {g.ui.confirm=confirm;}
      const tier=r.transcendenceTier;accept();return r.transcendenceTier>tier;
    }
    case 'disable_holy_genocide': {
      if(!g.religion.activeHolyGenocide&&!g.religion.getTU('holyGenocide').on)return false;
      const confirm=g.ui.confirm;g.ui.confirm=(_title,_text,yes)=>yes();
      try {g.religion.turnHGOff();return true;}finally{g.ui.confirm=confirm;}
    }
    case 'buy_religious': {
      const [[kind,name]]=Object.entries(id.upgrade);
      if(!g.religionTab.visible||kind==='sun'&&g.challenges.isActive('atheism')||kind==='ziggurat'&&!g.bld.get('ziggurat').on||kind==='cryptotheology'&&!g.science.get('cryptotheology').researched||id.amount?.count===0)return false;
      const Controller=kind==='sun'?s.com.nuclearunicorn.game.ui.ReligionBtnController:kind==='ziggurat'?s.com.nuclearunicorn.game.ui.ZigguratBtnController:s.classes.ui.TranscendenceBtnController;
      const controller=new Controller(g),row=kind==='sun'?g.religion.getRU(name):kind==='ziggurat'?g.religion.getZU(name):g.religion.getTU(name);
      const model=controller.fetchModel({id:name,prices:row.prices});if(!model.visible)return false;
      const old=g.opts.noConfirm,batch=g.opts.batchSize;g.opts.noConfirm=true;
      try {if(id.amount==='all')return controller.buyItemAll(model).itemBought;
        g.opts.batchSize=id.amount.count;return controller.buyItem(model,{ctrlKey:true}).itemBought;
      } finally {g.opts.noConfirm=old;g.opts.batchSize=batch;}
    }
    case 'sell_religious': {
      const controller=new s.com.nuclearunicorn.game.ui.ReligionBtnController(g),model=controller.fetchModel({id:id.upgrade});
      if(!controller.hasSellLink(model)||id.amount?.count===0)return false;
      return controller.sellInternal(model,id.amount==='all'?0:Math.max(0,model.metadata.val-id.amount.count),true)>0;
    }
    case 'sign_pact':case 'repay_pact_debt': {
      const name=kind==='repay_pact_debt'?'payDebt':id.pact,row=g.religion.getPact(name);
      if(!row.unlocked||id?.amount?.count===0)return false;
      const controller=new s.com.nuclearunicorn.game.ui.PactsBtnController(g),model=controller.fetchModel({id:name,prices:row.prices});
      const old=g.opts.noConfirm,batch=g.opts.batchSize;g.opts.noConfirm=true;
      try {if(id?.amount==='all')return controller.buyItemAll(model).itemBought;
        g.opts.batchSize=id?.amount?.count||1;return controller.buyItem(model,{ctrlKey:true}).itemBought;
      }finally{g.opts.noConfirm=old;g.opts.batchSize=batch;}
    }
    case 'religious_transform': {
      const transform=id.transform,r=g.religion;
      if(!g.religionTab.visible||!g.bld.get('ziggurat').on)return false;
      const controller=transform==='unicorns'?r.unicornSacController:new s.classes.ui.religion.TransformBtnController(g,transform==='alicorns'?{
        gainMultiplier(){return 1+g.getEffect('tcRefineRatio');},gainedResource:'timeCrystal',applyAtGain(){g.upgrade({zigguratUpgrades:['skyPalace','unicornUtopia','sunspire']});},
      }:{gainMultiplier(){return 1+g.getEffect('relicRefineRatio')*r.getZU('blackPyramid').getEffectiveValue(g);},gainedResource:'relic'});
      const [name,val]=transform==='unicorns'?['unicorns',2500]:transform==='alicorns'?['alicorn',25]:['timeCrystal',25];
      if(transform==='alicorns'&&g.resPool.get(name).value<val&&!(g.resPool.get(name).value>0&&g.resPool.get('timeCrystal').unlocked)||transform==='time_crystals'&&g.resPool.get(name).value<val)return false;
      const model=controller.fetchModel({prices:[{name,val}]});let succeeded=false;
      if(typeof id.amount==='object')controller.transformFixed(model,id.amount.count,null,result=>{succeeded=result;});
      else controller.transform(model,{all:1,half:2,fifth:5}[id.amount],null,result=>{succeeded=result;});return succeeded;
    }
    case 'refine_tears': {
      if(!g.religionTab.visible||!g.bld.get('ziggurat').on||!g.religion.getZU('blackPyramid').unlocked||!id)return false;
      const controller=new s.classes.ui.religion.RefineTearsBtnController(g),model=controller.fetchModel({prices:[{name:'tears',val:10000}]});
      return controller.buyItem(model,null,id).itemBought;
    }
    case 'pin_trade_partner': {
      const race=g.diplomacy.get(id);if(!race.unlocked)return false;race.pinned=!race.pinned;return true;
    }
    case 'auto_pin_elders': g.diplomacy.get('leviathans').autoPinned=!g.diplomacy.get('leviathans').autoPinned;return true;
    case 'trade': {
      const race=g.diplomacy.get(id.race);
      if(!race.unlocked)return false;
      const maximum=g.diplomacy.getMaxTradeAmt(race)||0;
      const amount=typeof id.amount==='object'?id.amount.count:id.amount==='half'?Math.floor(maximum/2):id.amount==='fifth'?Math.floor(maximum/5):maximum;
      if(!amount||!Number.isFinite(amount)||!g.diplomacy.hasMultipleResources(race,amount))return false;
      g.diplomacy.tradeMultiple(race,amount);return true;
    }
    case 'explore': {
      if(!g.diplomacy.hasUnlockedRaces()||g.resPool.get('manpower').value<1000)return false;
      g.resPool.addResEvent('manpower',-1000);
      const controller=new s.classes.trade.ui.SendExplorersButtonController(g);
      controller.clickHandler(controller.fetchModel({}),{});return true;
    }
    case 'build_embassy': {
      const race=g.diplomacy.get(id.nation);
      if(!race.unlocked||!race.embassyPrices||!g.science.get('writing').researched||id.amount?.count===0)return false;
      const controller=new s.classes.diplomacy.ui.EmbassyButtonController(g),model=controller.fetchModel({race,prices:race.embassyPrices});
      const old=g.opts.noConfirm,batch=g.opts.batchSize;g.opts.noConfirm=true;
      try {if(id.amount==='all')return controller.buyItemAll(model).itemBought;
        g.opts.batchSize=id.amount.count;return controller.buyItem(model,{ctrlKey:true}).itemBought;
      } finally {g.opts.noConfirm=old;g.opts.batchSize=batch;}
    }
    case 'feed_elders': {
      if(!g.diplomacy.get('leviathans').unlocked)return false;
      g.diplomacy.feedElders(id==='all'?Number.MAX_VALUE:id.count);return true;
    }
    case 'set_stage': {
      const row=g.bld.get(id.building),stage=id.stage;
      if(!row.unlocked||!row.stages?.[stage]||(row.stage||0)===stage||stage>(row.stage||0)&&!row.stages[stage].stageUnlocked)return false;
      const controller=new s.classes.ui.btn.StagingBldBtnController(g),model=controller.fetchModel({building:id.building});
      controller.deltagrade(model,stage-(row.stage||0));
      return true;
    }
    case 'build_batch': {
      const row=g.bld.get(id.building),Controller=row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;
      const controller=new Controller(g),model=controller.fetchModel({building:id.building});
      if(!model.visible||id.amount?.count===0)return false;
      const old=g.opts.noConfirm,batch=g.opts.batchSize;
      g.opts.noConfirm=true;
      const confirmed=s.dojo.Deferred,confirm=g.ui.confirm;
      s.dojo.Deferred=class {callback(result){this.result=result;}};g.ui.confirm=(_title,_text,yes)=>yes();
      try {
        if(id.amount==='all'){const result=controller.buyItemAll(model);return result.def?.result?.itemBought??result.itemBought;}
        g.opts.batchSize=id.amount.count;
        const result=controller.buyItem(model,{ctrlKey:true});return result.def?.result?.itemBought??result.itemBought;
      }finally{g.opts.noConfirm=old;g.opts.batchSize=batch;s.dojo.Deferred=confirmed;g.ui.confirm=confirm;}
    }
    case 'sell_batch': {
      const row=g.bld.get(id.building),Controller=row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;
      if(!row.val||id.amount?.count===0)return false;
      const controller=new Controller(g),model=controller.fetchModel({building:id.building});
      const count=id.amount==='all'?row.val:Math.min(row.val,id.amount.count);
      return controller.sellInternal(model,row.val-count,false)>0;
    }
    case 'automate': {
      const row=g.bld.get(id),Controller=row.stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;
      const controller=new Controller(g),model=controller.fetchModel({building:id});
      if(!row.val||typeof row.isAutomationEnabled!=='boolean')return false;
      controller.handleToggleAutomationLinkClick(model);return true;
    }
    case 'craft_batch': {
      const craft=g.workshop.getCraft(id.craft);
      if(!g.workshopTab.visible||!craft.unlocked)return false;
      const maximum=g.workshop.getCraftAllCount(id.craft);
      const [fixed,fraction]={small:[1,0.01],medium:[25,0.05],large:[100,0.1],all:[0,1]}[id.amount];
      const count=Math.max(fixed,Math.floor(maximum*fraction));
      if(count<=0)return false;
      const result=g.workshop.craft(id.craft,count);
      g.updateResources();return result;
    }
    case 'enqueue': {
      const [targetKind,target]=Object.entries(id.target)[0];
      let type,name;
      if(id.target==='cheapest_embassy'){type='embassies';name='cheapest';}
      else if(targetKind==='embassy'){type='embassies';name=target;}
      else if(targetKind==='building'){type='buildings';name=target;}
      else if(targetKind==='research'){type='tech';name=target;}
      else {const [kind,id]=Object.entries(target)[0];name=id;type={upgrade:'upgrades',policy:'policies',zebra_upgrade:'zebraUpgrades',religion:'religion',ziggurat:'zigguratUpgrades',transcendence:'transcendenceUpgrades',mission:'spaceMission',space:'spaceBuilding',chronoforge:'chronoforge',void_space:'voidSpace'}[kind];}
      if(!g.time.queue.queueSources[type]||!g.time.queue.getQueueOptionsUnsorted(type).some(row=>row.name===name))return false;
      const before=JSON.stringify(g.time.queue.queueItems);
      const batch=g.opts.batchSize;
      try{
        if(id.amount==='fill')g.time.queue.addToQueue(name,type,null,{shiftKey:true});
        else {if(!id.amount.count)return false;g.opts.batchSize=id.amount.count;g.time.queue.addToQueue(name,type,null,{ctrlKey:true});}
      }finally{g.opts.batchSize=batch;}
      return JSON.stringify(g.time.queue.queueItems)!==before;
    }
    case 'remove_queued': {
      const row=g.time.queue.queueItems[id.index];
      if(!row||id.count<=0||id.count>row.value)return false;
      return g.time.queue.remove(id.index,id.count);
    }
    case 'move_queued': return id.direction==='earlier'?g.time.queue.pushFront(id.index):g.time.queue.pushBack(id.index);
    case "gather": g.bld.gatherCatnip(); return true;
    case "toggle_pause": g.togglePause(); return true;
    case "observe": if (!g.calendar.observeRemainingTime) return false; g.calendar.observeHandler(); return true;
    case "build": {
      const Controller = g.bld.get(id).stages ? s.classes.ui.btn.StagingBldBtnController : s.classes.ui.btn.BuildingBtnModernController;
      const controller = new Controller(g);
      const model = controller.fetchModel({ building: id });
      if (!model.visible) return false;
      return controller.buyItem(model).itemBought;
    }
    case "refine": {
      const controller = new s.classes.game.ui.RefineCatnipButtonController(g);
      const model = controller.fetchModel({ prices: [{ name: "catnip", val: g.workshop.get('advancedRefinement').researched?50:100 }], handler: () => g.bld.refineCatnip() });
      return controller.buyItem(model).itemBought;
    }
    case "refine_batch": {
      const controller=new s.classes.game.ui.RefineCatnipButtonController(g);
      const cost=g.workshop.get('advancedRefinement').researched?50:100;
      if(g.resPool.get('catnip').value<100*cost)return false;
      controller.handleX100Click({prices:[{name:'catnip',val:cost}]});
      return true;
    }
    case "research": {
      if (!g.libraryTab.visible) return false;
      const controller = new s.com.nuclearunicorn.game.ui.TechButtonController(g);
      const model = controller.fetchModel({ id });
      if (!model.visible) return false;
      return controller.buyItem(model).itemBought;
    }
    case "assign":
      if (!g.village.getJob(id).unlocked || g.village.getFreeKittens()<=0 || g.village.getJobLimit(id)<=g.village.getWorkerKittens(id)) return false;
      {const controller=new s.com.nuclearunicorn.game.ui.JobButtonController(g);controller.assignJobs(controller.fetchModel({job:id}),1);}
      return true;
    case "make_leader": {
      if(!g.science.get("civil").researched||g.challenges.isActive("anarchy"))return false;
      const kitten=g.village.sim.kittens.find(kitten=>require('./reference.cjs').kittenId(g,kitten)===id);
      if(!kitten)return false;
      g.village.makeLeader(kitten);
      return g.village.leader===kitten && kitten.isLeader;
    }
    case "remove_leader": if(!g.science.get("civil").researched)return false;g.village.removeLeader();return true;
    case "promote": {
      if(!g.science.get("civil").researched||g.challenges.isActive("anarchy"))return false;
      const kitten=g.village.sim.kittens.find(kitten=>require('./reference.cjs').kittenId(g,kitten)===id);
      return !!kitten && g.village.sim.promote(kitten)>0;
    }
    case "favorite":case "unassign_kitten": {
      if(!g.science.get("civil").researched)return false;
      const kitten=g.village.sim.kittens.find(kitten=>require('./reference.cjs').kittenId(g,kitten)===id);
      if(!kitten)return false;
      if(kind==='favorite')kitten.favorite=!kitten.favorite;
      else {if(!kitten.job)return false;g.village.unassignJob(kitten);g.village.updateResourceProduction();}
      return true;
    }
    case "optimize_jobs":case "promote_all":case "promote_repeatedly": {
      if(!g.village.canHaveLeaderOrPromote()||!g.village.leader)return false;
      if(kind==='optimize_jobs')g.village.optimizeJobs();
      else if(kind==='promote_all')g.village.promoteKittens();else g.village.promoteKittensRepeatedly();
      return true;
    }
    case "festival": {
      const controller=new s.classes.village.ui.FestivalButtonController(g);
      const prices=[{name:"manpower",val:1500},{name:"culture",val:5000},{name:"parchment",val:2500}];
      const model=controller.fetchModel({prices,handler:()=>g.village.holdFestival(1)});
      if(!model.visible || id<=0 || id>1&&!g.prestige.getPerk("carnivals").researched)return false;
      if(id===1)return controller.buyItem(model).itemBought;
      let succeeded=false;
      controller._newLink(id).handler(null,result=>{succeeded=result;});
      return succeeded;
    }
    case "hunt": {
      const controller=new s.classes.village.ui.HuntButtonController(g);
      const cost=100-g.getEffect('huntCatpowerDiscount');
      const model=controller.fetchModel({prices:[{name:'manpower',val:cost}]});
      if(!model.visible)return false;
      if(typeof id==='object') {
        const squads=Math.min(g.village.getMaxHuntAmt(),id.squads);
        if(squads<1)return false;
        if(id.squads===1)return controller.buyItem(model).itemBought;
        const batch=g.opts.batchSize;g.opts.batchSize=id.squads;
        try{return controller.buyItem(model,{ctrlKey:true}).itemBought;}finally{g.opts.batchSize=batch;}
      }
      const maximum=g.village.getMaxHuntAmt();
      if(Math.floor(maximum/({fifth:5,half:2,all:1}[id]))<1)return false;
      ({fifth:()=>g.village.huntFifth(),half:()=>g.village.huntHalf(),all:()=>g.village.huntAll()}[id])();
      return true;
    }
    case "unassign":
      if (!g.village.getJob(id).value) return false;
      {const controller=new s.com.nuclearunicorn.game.ui.JobButtonController(g);controller.unassignJobs(controller.fetchModel({job:id}),1);}
      return true;
    case "purchase": {
      const [[kind,name]]=Object.entries(id);
      if(kind==='perk') {
        const controller=new s.classes.ui.PrestigeBtnController(g),model=controller.fetchModel({id:name});
        if(!model.visible)return false;
        return controller.buyItem(model).itemBought;
      }
      if(kind==='policy') {
        if(!g.libraryTab.visible)return false;
        const controller=new s.classes.ui.PolicyBtnController(g),model=controller.fetchModel({id:name});
        if(!model.visible)return false;
        return controller.buyItem(model,{boughtByQueue:true}).itemBought;
      }
      if(kind!=="upgrade") throw new Error(`Unsupported reference purchase ${kind}`);
      const upgrade=g.workshop.get(name);
      if(!g.workshopTab.visible) return false;
      const controller=new s.com.nuclearunicorn.game.ui.UpgradeButtonController(g);
      const model=controller.fetchModel({id:upgrade.name});
      if(!model.visible) return false;
      return controller.buyItem(model).itemBought;
    }
    case "craft": {
      const [resource,amount]=id;
      const recipe=g.workshop.getCraft(resource);
      if(!g.workshopTab.visible||!recipe?.unlocked) return false;
      const succeeded=g.workshop.craft(resource,amount);
      g.updateResources();
      return succeeded;
    }
    case "assign_engineer":case "unassign_engineer": {
      const craft=g.workshop.getCraft(id);
      if(!g.workshopTab.visible||!g.science.get('mechanization').researched||!craft?.unlocked)return false;
      const controller=new s.com.nuclearunicorn.game.ui.CraftButtonController(g);
      const model=controller.fetchModel({craft:id});
      const before=craft.value;
      if(kind==='assign_engineer')controller.assignCraftJob(model,1);else controller.unassignCraftJob(model,1);
      return craft.value!==before;
    }
    case "toggle": {
      const Controller=g.bld.get(id).stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;
      const controller=new Controller(g),model=controller.fetchModel({building:id});
      if(!model.metadata.togglable&&!model.metadata.togglableOnOff||!model.metadata.val) return false;
      if(model.metadata.on) controller.offAll(model);else controller.onAll(model);
      return true;
    }
    case "sell": {
      const Controller=g.bld.get(id).stages?s.classes.ui.btn.StagingBldBtnController:s.classes.ui.btn.BuildingBtnModernController;
      const controller=new Controller(g),model=controller.fetchModel({building:id});
      if(!model.metadata.val) return false;
      return controller.sellInternal(model,model.metadata.val-1,false)===1;
    }
    default: throw new Error(`Unknown action ${kind}`);
  }
}

module.exports={action};
