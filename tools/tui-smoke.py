import os,pty,fcntl,termios,struct,select,time,tempfile,json,signal
from copy import deepcopy
from datetime import datetime
from pathlib import Path
binary=str(Path('target/debug/kitten-rs').resolve())
children=[]
def start(save,width=180):
    pid,fd=pty.fork()
    if pid==0:
        fcntl.ioctl(1,termios.TIOCSWINSZ,struct.pack('HHHH',40,width,0,0))
        os.environ['TERM']='xterm-256color'
        os.execv(binary,[binary,'--save',str(save)])
    children.append((pid,fd))
    return pid,fd

def drain(fd):
    if select.select([fd],[],[],0.05)[0]:
        try:return os.read(fd,65536)
        except OSError:return b''
    return b''

def receive(fd,needle,timeout=6):
    data=b''
    end=time.monotonic()+timeout
    while needle not in data and time.monotonic()<end:data+=drain(fd)
    assert needle in data,('Expected terminal output',needle,data[-1000:])
    return data

def await_saved(fd,path,amount,owned_building=None):
    end=time.monotonic()+6
    while time.monotonic()<end:
        drain(fd)
        if path.exists():
            state=json.loads(path.read_text())['game']
            if state['resources'][0]['amount']==amount and state['paused'] and (owned_building is None or state['buildings'][owned_building]['count']>0):return
    raise AssertionError(('Save did not reach expected state',path.read_text() if path.exists() else 'absent'))

def await_run(fd,path,resets):
    end=time.monotonic()+6
    while time.monotonic()<end:
        drain(fd)
        state=json.loads(path.read_text())['game']
        if state['statistics']['lifetime']['resets']==resets:return state
    raise AssertionError(('Reset was not saved',path.read_text()))

def save_after(fd,path,keys=b''):
    before=path.stat()
    os.write(fd,keys+b's')
    end=time.monotonic()+6
    while time.monotonic()<end:
        drain(fd)
        current=path.stat()
        if (current.st_ino,current.st_mtime_ns)!=(before.st_ino,before.st_mtime_ns):
            return json.loads(path.read_text())['game']
    raise AssertionError(('Save key was not processed',str(path)))

def finish(pid,fd):
    end=time.monotonic()+6
    while time.monotonic()<end:
        drain(fd)
        status=os.waitpid(pid,os.WNOHANG)
        if status[0]:
            children.remove((pid,fd))
            return os.waitstatus_to_exitcode(status[1])
    raise AssertionError('TUI did not exit')

try:
    with tempfile.TemporaryDirectory(prefix='kitten-rs-pty-') as directory:
        save=Path(directory)/'game.json'
        startup_date=datetime.now().date()
        pid,fd=start(save)
        receive(fd,b'Bonfire')
        os.write(fd,b'ggggggggggps')
        await_saved(fd,save,10)
        other,other_fd=start(save)
        receive(other_fd,b'already in use')
        assert finish(other,other_fd)!=0
        os.close(other_fd)
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        attrs=termios.tcgetattr(fd)
        assert attrs[3]&termios.ICANON and attrs[3]&termios.ECHO,'Terminal mode was not restored'
        os.close(fd)
        assert json.loads(save.read_text())['game']['paused']
        if startup_date==datetime.now().date():
            startup_resources=json.loads(Path('crates/kitten-core/data/alpha-r3.json').read_text())['resources']
            box_index=next(i for i,row in enumerate(startup_resources) if row['name']=='elderBox')
            assert json.loads(save.read_text())['game']['resources'][box_index]['amount']==(1 if startup_date.month==12 and startup_date.day>=15 else 0)
        assert Path(str(save)+'.bak').exists()
        pid,fd=start(save,70)
        receive(fd,b'Bonfire')
        os.write(fd,b'gq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(save.read_text())['game']['resources'][0]['amount']==11
        fixture=json.loads(Path('crates/kitten-core/tests/fixtures/rules-alpha-r3.json').read_text())
        state=next(s for s in fixture['scenarios'] if s['name']=='mining_smelting_workshop_and_crafting')['initial']
        advanced=Path(directory)/'wide.json'
        envelope=json.loads(save.read_text())
        advanced.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(advanced)
        data=receive(fd,b'Science')
        assert b'Bonfire' in data and b'Village' in data
        os.write(fd,b'\t\tpsq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(Path(str(advanced)+'.ui.json').read_text())['focus']==2
        festival=Path(directory)/'festival.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='festivals_start_refresh_and_accelerate_arrivals')['initial']
        festival.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(festival)
        receive(fd,b'Hold festival x1')
        os.write(fd,b'\tp\rs')
        await_saved(fd,festival,5000)
        saved=json.loads(festival.read_text())['game']
        assert saved['calendar']['festival_days']==400
        resource_ids=json.loads(Path('crates/kitten-core/data/alpha-r3.json').read_text())['resources']
        for resource,cost in [('manpower',1500),('culture',5000),('parchment',2500)]:
            index=next(i for i,row in enumerate(resource_ids) if row['name']==resource)
            assert saved['resources'][index]['amount']==state['resources'][index]['amount']-cost
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        pid,fd=start(festival,70)
        receive(fd,b'Hold festival x1')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(festival.read_text())['game']['calendar']['festival_days']==400
        census=Path(directory)/'census.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='leader_promotion_and_cache_phase')['initial']
        census.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(census)
        receive(fd,b'Bonfire')
        os.write(fd,b'p]]]]\rfvs')
        await_saved(fd,census,5000)
        saved=json.loads(census.read_text())['game']
        assert saved['village']['leader']=={'appointed':2}
        kitten=next(kitten for kitten in saved['village']['kittens'] if kitten['id']==2)
        assert kitten['rank']==3 and kitten['favorite']
        gold=next(i for i,row in enumerate(resource_ids) if row['name']=='gold')
        assert saved['resources'][gold]['amount']==state['resources'][gold]['amount']-75
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        pid,fd=start(census,70)
        receive(fd,b'Census')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(census.read_text())['game']['village']['leader']=={'appointed':2}
        policies=Path(directory)/'policies.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='policy_liberty_mutual_exclusion_and_cache_phase')['initial']
        state['paused']=True
        policies.write_text(json.dumps({**envelope,'game':state}))
        Path(str(policies)+'.ui.json').write_text(json.dumps({'panels':['Policies','Village','Science'],'focus':0}))
        pid,fd=start(policies)
        receive(fd,b'Policies')
        os.write(fd,b'\r')
        receive(fd,b'Adopt policy')
        os.write(fd,b'ns')
        await_saved(fd,policies,5000)
        assert not json.loads(policies.read_text())['game']['items']['policies']['researched']
        os.write(fd,b'\ryq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(policies.read_text())['game']
        assert 'liberty' in saved['items']['policies']['researched']
        assert 'tradition' in saved['items']['policies']['blocked']
        culture=next(i for i,row in enumerate(resource_ids) if row['name']=='culture')
        assert saved['resources'][culture]['amount']==state['resources'][culture]['amount']-150
        pid,fd=start(policies,70)
        receive(fd,b'Policies')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert 'liberty' in json.loads(policies.read_text())['game']['items']['policies']['researched']
        hunting=Path(directory)/'hunting.json'
        hunt_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/hunting-alpha-r3.json').read_text())
        state=next(s for s in hunt_fixture['scenarios'] if s['name']=='gold_ore_settled_0.5')['initial']
        state['paused']=True
        hunting.write_text(json.dumps({**envelope,'game':state}))
        Path(str(hunting)+'.ui.json').write_text(json.dumps({'panels':['Village','Bonfire','Science'],'focus':0}))
        pid,fd=start(hunting)
        receive(fd,b'Send hunters x1')
        os.write(fd,b'\rq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(hunting.read_text())['game']
        manpower=next(i for i,row in enumerate(resource_ids) if row['name']=='manpower')
        assert saved['resources'][manpower]['amount']==state['resources'][manpower]['amount']-100
        pid,fd=start(hunting,70)
        receive(fd,b'Send hunters x1')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(hunting.read_text())['game']['resources'][manpower]['amount']==saved['resources'][manpower]['amount']
        engineers=Path(directory)/'engineers.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='engineer_specialties_without_register')['initial']
        state['paused']=True
        engineers.write_text(json.dumps({**envelope,'game':state}))
        Path(str(engineers)+'.ui.json').write_text(json.dumps({'panels':['Workshop','Bonfire','Village'],'focus':0}))
        pid,fd=start(engineers)
        receive(fd,b'Workshop')
        upgrade_count=sum(1 for _ in state['items']['upgrades']['unlocked'])
        os.write(fd,b'j'*upgrade_count+b'aq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(engineers.read_text())['game']
        assert sum(cat['engineer_specialty']=='wood' for cat in saved['village']['kittens'])==1
        pid,fd=start(engineers,70)
        receive(fd,b'Workshop')
        os.write(fd,b'j'*upgrade_count+b'-q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert all(cat['engineer_specialty'] is None for cat in json.loads(engineers.read_text())['game']['village']['kittens'])
        queue_save=Path(directory)/'queue.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='queue_reorder_remove_and_bounds')['initial']
        state['paused']=True
        queue_save.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(queue_save)
        receive(fd,b'Bonfire')
        os.write(fd,b'jjbsq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(queue_save.read_text())['game']
        assert saved['queue']['entries']==[{'target':{'building':'field'},'count':1}]
        assert saved['resources'][0]['amount']==5000
        Path(str(queue_save)+'.ui.json').write_text(json.dumps({'panels':['Queue','Village','Science'],'focus':0}))
        pid,fd=start(queue_save,70)
        receive(fd,b'Queue')
        os.write(fd,b'\x1b[3~q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert not json.loads(queue_save.read_text())['game']['queue']['entries']
        housing=Path(directory)/'housing-confirmation.json'
        housing_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/housing-confirmation-alpha-r3.json').read_text())
        state=housing_fixture['cases'][0]['initial']
        housing.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(housing)
        receive(fd,b'Leave Iron Will')
        os.write(fd,b'pns')
        await_saved(fd,housing,1000)
        saved=json.loads(housing.read_text())['game']
        assert saved['iron_will'] and saved['buildings'][1]['count']==0
        os.write(fd,b'jjj\ryq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(housing.read_text())['game']
        assert not saved['iron_will'] and saved['buildings'][1]['count']==1
        assert saved['resources'][1]['amount']==995
        assert saved['queue']['entries']==[{'target':{'building':'hut'},'count':1}]
        stages=Path(directory)/'stages.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='stage_transition_library_1')['initial']
        state['paused']=True
        stages.write_text(json.dumps({**envelope,'game':state}))
        definitions=json.loads(Path('crates/kitten-core/data/alpha-r3.json').read_text())['buildings']
        library=next(i for i,row in enumerate(definitions) if row['name']=='library')
        library_row=2+sum(row['unlocked'] for row in state['buildings'][:library])
        pid,fd=start(stages)
        receive(fd,b'Bonfire')
        os.write(fd,b'j'*library_row+b'u')
        receive(fd,b'Change stage')
        os.write(fd,b'ns')
        await_saved(fd,stages,5000)
        assert json.loads(stages.read_text())['game']['buildings'][library]['count']==3
        os.write(fd,b'uyq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(stages.read_text())['game']
        assert saved['buildings'][library]['stage']==1 and saved['buildings'][library]['count']==0
        pid,fd=start(stages,70)
        receive(fd,b'Data Center')
        os.write(fd,b'j'*library_row+b'A')
        receive(fd,b'affordable')
        os.write(fd,b'ys')
        await_saved(fd,stages,saved['resources'][0]['amount'],library)
        assert json.loads(stages.read_text())['game']['buildings'][library]['count']>0
        os.write(fd,b'D')
        receive(fd,b'refund')
        os.write(fd,b'yq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(stages.read_text())['game']['buildings'][library]['count']==0
        food=Path(directory)/'food-confirmation.json'
        state=next(s for s in fixture['scenarios'] if s['name']=='craft_shortcuts_wood_and_winter_food_cache')['initial']
        state['paused']=True
        food.write_text(json.dumps({**envelope,'game':state}))
        Path(str(food)+'.ui.json').write_text(json.dumps({'panels':['Workshop','Bonfire','Village'],'focus':0}))
        pid,fd=start(food)
        receive(fd,b'Workshop')
        os.write(fd,b'j'*len(state['items']['upgrades']['unlocked'])+b'*')
        receive(fd,b'Cached')
        os.write(fd,b'ns')
        await_saved(fd,food,5000)
        os.write(fd,b'*yq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(food.read_text())['game']['resources'][0]['amount']==0
        trade_save=Path(directory)/'trade.json'
        trade_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/trade-alpha-r3.json').read_text())
        state=next(s for s in trade_fixture['scenarios'] if s['name']=='trade_lizards_season_0_0.5')['initial']
        state['paused']=True
        trade_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(trade_save)+'.ui.json').write_text(json.dumps({'panels':['Trade','Bonfire','Village'],'focus':0}))
        pid,fd=start(trade_save)
        receive(fd,b'Send explorers')
        os.write(fd,b'j\rfq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(trade_save.read_text())['game']
        assert 'lizards' in saved['diplomacy']['pinned']
        assert saved['statistics']['current_run']['trades']==1
        assert saved['resources'][manpower]['amount']==state['resources'][manpower]['amount']-50
        pid,fd=start(trade_save,70)
        receive(fd,b'Trade')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(trade_save.read_text())['game']['statistics']['current_run']['trades']==1
        embassy_save=Path(directory)/'embassy.json'
        state=next(s for s in trade_fixture['scenarios'] if s['name']=='embassy_batches_and_policy_thresholds_0.5')['initial']
        state['paused']=True
        embassy_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(embassy_save)+'.ui.json').write_text(json.dumps({'panels':['Trade','Bonfire','Village'],'focus':0}))
        pid,fd=start(embassy_save)
        receive(fd,b'Send explorers')
        os.write(fd,b'j'*8+b'\r')
        receive(fd,b'Build all embassies')
        os.write(fd,b'ns')
        await_saved(fd,embassy_save,5000)
        assert json.loads(embassy_save.read_text())['game']['diplomacy']['embassies'][3]==0
        os.write(fd,b'\ryq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(embassy_save.read_text())['game']['diplomacy']['embassies'][3]>0
        religion_save=Path(directory)/'religion.json'
        religion_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/religion-alpha-r3.json').read_text())
        state=next(s for s in religion_fixture['scenarios'] if s['name']=='solar_revolution_and_order_of_the_void_0.5')['initial']
        state['paused']=True
        religion_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(religion_save)+'.ui.json').write_text(json.dumps({'panels':['Religion','Bonfire','Village'],'focus':0}))
        pid,fd=start(religion_save)
        receive(fd,b'Praise the sun')
        os.write(fd,b'\rj\r')
        receive(fd,b'Adore the galaxy')
        os.write(fd,b'nq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(religion_save.read_text())['game']
        assert saved['religion']['worship']>state['religion']['worship']
        assert saved['religion']['epiphany']==state['religion']['epiphany']
        faith_index=next(i for i,row in enumerate(resource_ids) if row['name']=='faith')
        assert saved['resources'][faith_index]['amount']==0.0001
        pid,fd=start(religion_save,70)
        receive(fd,b'Praise the sun')
        os.write(fd,b'j\r')
        receive(fd,b'Convert')
        os.write(fd,b'yq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(religion_save.read_text())['game']
        assert saved['religion']['worship']==0.01
        assert saved['religion']['epiphany']>state['religion']['epiphany']
        prestige_save=Path(directory)/'prestige.json'
        prestige_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/prestige-alpha-r3.json').read_text())
        state=next(s for s in prestige_fixture['scenarios'] if s['name']=='purchase_engeneering')['initial']
        state['paused']=True
        prestige_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(prestige_save)+'.ui.json').write_text(json.dumps({'panels':['Metaphysics','Bonfire','Village'],'focus':0}))
        pid,fd=start(prestige_save)
        receive(fd,b'Enlightenment')
        os.write(fd,b'\rq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(prestige_save.read_text())['game']
        assert 'engeneering' in saved['items']['perks']['researched']
        paragon_index=next(i for i,row in enumerate(resource_ids) if row['name']=='paragon')
        assert saved['resources'][paragon_index]['amount']==state['resources'][paragon_index]['amount']-5
        pid,fd=start(prestige_save,70)
        receive(fd,b'Enlightenment')
        os.write(fd,b'\rq')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(prestige_save.read_text())['game']['resources'][paragon_index]['amount']==saved['resources'][paragon_index]['amount']
        burn_save=Path(directory)/'burn.json'
        state=next(s for s in prestige_fixture['scenarios'] if s['name']=='burn_100.5_iw_true_star_false')['initial']
        state['paused']=True
        burn_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(burn_save)+'.ui.json').write_text(json.dumps({'panels':['Metaphysics','Bonfire','Village'],'focus':0}))
        pid,fd=start(burn_save)
        receive(fd,b'Burn paragon')
        os.write(fd,b'j'*len(state['items']['perks']['unlocked'])+b'\r')
        receive(fd,b'Burn all')
        os.write(fd,b'y')
        receive(fd,b'Confirm burning')
        os.write(fd,b'y')
        receive(fd,b'Will?')
        os.write(fd,b'n\ryyyq')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(burn_save.read_text())['game']
        burned_index=next(i for i,row in enumerate(resource_ids) if row['name']=='burnedParagon')
        assert saved['resources'][paragon_index]['amount']==0
        assert saved['resources'][burned_index]['amount']==105.5
        assert not saved['iron_will']
        awards_save=Path(directory)/'awards.json'
        awards_fixture=json.loads(Path('crates/kitten-core/tests/fixtures/achievements-alpha-r3.json').read_text())
        state=next(s for s in awards_fixture['scenarios'] if s['name']=='statistics_and_achievement_pages_0.5')['initial']
        state['paused']=True
        awards_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(awards_save)+'.ui.json').write_text(json.dumps({'panels':['Stats','Achievements','Bonfire'],'focus':0}))
        pid,fd=start(awards_save)
        receive(fd,b'Run number 5')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        Path(str(awards_save)+'.ui.json').write_text(json.dumps({'panels':['Stats','Achievements','Bonfire'],'focus':1}))
        pid,fd=start(awards_save,70)
        receive(fd,b'Unicorn Conspiracy')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        reset_save=Path(directory)/'reset.json'
        state=deepcopy(envelope['game'])
        reset_save.write_text(json.dumps({**envelope,'game':state}))
        resets=state['statistics']['lifetime']['resets']
        pid,fd=start(reset_save,70)
        receive(fd,b'Bonfire')
        cancelled=save_after(fd,reset_save,b'Rn')
        assert cancelled['statistics']['lifetime']['resets']==resets
        assert cancelled['resources'][0]['amount']==state['resources'][0]['amount']
        os.write(fd,b'Ry')
        saved=await_run(fd,reset_save,resets+1)
        assert saved['resources'][0]['amount']==0
        backup=json.loads(Path(str(reset_save)+'.bak').read_text())['game']
        assert backup['statistics']['lifetime']['resets']==resets
        assert backup['resources'][0]['amount']==state['resources'][0]['amount']
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        challenge_save=Path(directory)/'challenges.json'
        state=deepcopy(envelope['game'])
        state['items']['perks']['researched'].append('adjustmentBureau')
        challenge_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(challenge_save)+'.ui.json').write_text(json.dumps({'panels':['Challenges','Bonfire','Village'],'focus':0}))
        catalog=json.loads(Path('crates/kitten-core/data/alpha-r3.json').read_text())
        winter_index=next(i for i,row in enumerate(catalog['challenges']) if row['name']=='winterIsComing')
        pid,fd=start(challenge_save)
        receive(fd,b'Challenges')
        saved=save_after(fd,challenge_save,b'j\ran')
        assert saved['items']['challenges'][winter_index]['pending']
        assert saved['statistics']['lifetime']['resets']==resets
        os.write(fd,b'ay')
        saved=await_run(fd,challenge_save,resets+1)
        assert saved['items']['challenges'][winter_index]['active']
        assert not saved['items']['challenges'][winter_index]['pending']
        cancelled=save_after(fd,challenge_save,b'\rn')
        assert cancelled['statistics']['lifetime']['resets']==resets+1
        assert cancelled['items']['challenges'][winter_index]['active']
        os.write(fd,b'\ry')
        saved=await_run(fd,challenge_save,resets+2)
        assert saved['iron_will']
        assert not saved['items']['challenges'][winter_index]['active']
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        reserves_save=Path(directory)/'reserves.json'
        state=deepcopy(envelope['game'])
        state['items']['perks']['researched'].append('adjustmentBureau')
        state['iron_will']=False
        for challenge in state['items']['challenges']:challenge['active']=False
        state['challenges']['reserves']={'resources':{'wood':123},'kittens':[],'cryochambers':2}
        reserves_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(reserves_save)+'.ui.json').write_text(json.dumps({'panels':['Challenges','Bonfire','Village'],'focus':0}))
        pid,fd=start(reserves_save)
        receive(fd,b'Challenges')
        saved=save_after(fd,reserves_save,b'jjj\r')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        saved=json.loads(reserves_save.read_text())['game']
        wood_index=next(i for i,row in enumerate(resource_ids) if row['name']=='wood')
        used_index=next(i for i,row in enumerate(catalog['void_space']) if row['name']=='usedCryochambers')
        assert saved['resources'][wood_index]['amount']==123
        assert saved['items']['void_space'][used_index]['count']==2
        assert saved['challenges']['reserves']=={'resources':{},'kittens':[],'cryochambers':0}
        pid,fd=start(reserves_save,70)
        receive(fd,b'Anarchy')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        settings_save=Path(directory)/'settings.json'
        state=deepcopy(envelope['game'])
        state['resources'][0]['amount']=100
        state['paused']=True
        settings_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(settings_save)+'.ui.json').write_text(json.dumps({'panels':['Settings','Bonfire','Queue'],'focus':0}))
        pid,fd=start(settings_save,70)
        receive(fd,b'Enable offline')
        saved=save_after(fd,settings_save,b'j\rjj\r')
        assert not saved['time']['redshift_enabled'] and saved['time']['redshift_gflops_enabled']
        assert saved['settings']['iron_will_smelter_safety'] and saved['settings']['skip_confirmations']
        saved=save_after(fd,settings_save,b'r')
        assert saved['resources'][0]['amount']==0 and saved['resources'][wood_index]['amount']==1
        saved=save_after(fd,settings_save,b'z')
        assert saved['resources'][0]['amount']==100 and saved['resources'][wood_index]['amount']==0
        saved=save_after(fd,settings_save,b'Rn')
        assert saved['statistics']['lifetime']['resets']==state['statistics']['lifetime']['resets']
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        pid,fd=start(settings_save,70)
        receive(fd,b'Enable offline')
        saved=save_after(fd,settings_save)
        assert saved['settings']['skip_confirmations'] and saved['time']['redshift_gflops_enabled']
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        export_file=Path(directory)/'web-export.txt'
        pid,fd=start(settings_save,70)
        receive(fd,b'Enable offline')
        os.write(fd,b'jjjjj\r'+str(export_file).encode()+b'\r')
        end=time.monotonic()+6
        while not export_file.exists() and time.monotonic()<end:drain(fd)
        assert export_file.exists() and export_file.stat().st_size>0
        exported=export_file.read_bytes()
        saved=save_after(fd,settings_save,b'\rg')
        assert saved['resources'][0]['amount']==101
        saved=save_after(fd,settings_save,b'k\r'+str(export_file).encode()+b'\rn')
        assert saved['resources'][0]['amount']==101
        assert export_file.read_bytes()==exported
        invalid_web=Path(directory)/'invalid-web.txt'
        invalid_web.write_text('not a web save')
        os.write(fd,b'\r'+str(invalid_web).encode()+b'\r\x1b')
        time.sleep(0.15)  # Allow the terminal's standalone Escape key to finish decoding.
        saved=save_after(fd,settings_save)
        assert saved['resources'][0]['amount']==101 and invalid_web.read_text()=='not a web save'
        os.write(fd,b'\r'+str(export_file).encode()+b'\ry')
        end=time.monotonic()+6
        while time.monotonic()<end:
            drain(fd)
            saved=json.loads(settings_save.read_text())['game']
            if saved['resources'][0]['amount']==100:break
        assert saved['resources'][0]['amount']==100
        assert json.loads(Path(str(settings_save)+'.bak').read_text())['game']['resources'][0]['amount']==101
        assert not saved['paused']
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        active_save=Path(directory)/'active-buildings.json'
        state=deepcopy(envelope['game'])
        state['paused']=True
        for building in state['buildings']:building['unlocked']=False
        smelter_index=next(i for i,row in enumerate(catalog['buildings']) if row['name']=='smelter')
        state['buildings'][smelter_index].update({'unlocked':True,'count':60,'active':10})
        active_save.write_text(json.dumps({**envelope,'game':state}))
        pid,fd=start(active_save,70)
        receive(fd,b'Smelter')
        saved=save_after(fd,active_save,b'jjeUe')
        assert saved['buildings'][smelter_index]['active']==35
        saved=save_after(fd,active_save,b'e-de')
        assert saved['buildings'][smelter_index]['active']==0
        saved=save_after(fd,active_save,b'e+de')
        assert saved['buildings'][smelter_index]['active']==59
        saved=save_after(fd,active_save,b'eDe')
        assert saved['buildings'][smelter_index]['active']==34
        saved=save_after(fd,active_save,b'\x15')
        assert saved['buildings'][smelter_index]['active']==35
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        pid,fd=start(active_save,70)
        receive(fd,b'Smelter')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        assert json.loads(active_save.read_text())['game']['buildings'][smelter_index]['active']==35
        loadouts_save=Path(directory)/'loadouts.json'
        state=deepcopy(envelope['game'])
        state['iron_will']=False
        state['paused']=True
        kittens_index=next(i for i,row in enumerate(resource_ids) if row['name']=='kittens')
        state['resources'][kittens_index]['unlocked']=True
        state['items']['perks']['researched'].append('engeneering')
        loadouts_save.write_text(json.dumps({**envelope,'game':state}))
        Path(str(loadouts_save)+'.ui.json').write_text(json.dumps({'panels':['Loadouts','Bonfire','Queue'],'focus':0}))
        pid,fd=start(loadouts_save,70)
        receive(fd,b'Save current')
        saved=save_after(fd,loadouts_save,b'\rjjjfn\x15CLI team\r')
        loadouts=saved['village']['loadouts']['entries']
        assert len(loadouts)==1 and loadouts[0]['pinned']
        assert ''.join(chr(c) for c in loadouts[0]['title'])=='CLI team'
        saved=save_after(fd,loadouts_save,b'uL\r')
        assert saved['village']['loadouts']['selected']==0
        saved=save_after(fd,loadouts_save,b'\x1b[3~n')
        assert len(saved['village']['loadouts']['entries'])==1
        saved=save_after(fd,loadouts_save,b'\x1b[3~y')
        assert saved['village']['loadouts']['entries']==[]
        saved=save_after(fd,loadouts_save,b'kk\r')
        assert len(saved['village']['loadouts']['entries'])==8
        saved=save_after(fd,loadouts_save,b'[jjj\r]Dn')
        assert saved['settings']['skip_confirmations'] and len(saved['village']['loadouts']['entries'])==8
        saved=save_after(fd,loadouts_save,b'Dy')
        assert saved['village']['loadouts']['entries']==[]
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        pid,fd=start(loadouts_save,70)
        receive(fd,b'Save current')
        os.write(fd,b'q')
        assert finish(pid,fd)==0
        os.close(fd)
        print('PTY smoke passed: startup, gather/pawse/save/quit, save lock, backup, reload, 70/180-column layouts, three panels, focus persistence, festival, Census, policy confirmation/cancel/adoption/reload, hunting/reload, engineer assignment/unassignment/reload, queue enqueue/delete/reload, Iron Will confirmation/cancel/accept, stage confirmation/cancel/accept/reload, build all/sell all, food confirmation/cancel/accept, trade/pin/reload, embassy batch confirmation/cancel/accept, Praise, Adore confirmation/cancel/accept/reload, Metaphysics purchase/reload, Burn Paragon three confirmations/cancel/accept, Stats/Achievements/reload, Reset confirmation/cancel/commit/backup, challenge selection/cancel/start, Iron Will reset, reserves claim/reload, independent offline settings/reload, Undo, protected Reset with skip-confirmations, web export/file preservation/import preview cancel/invalid input/confirmation/backup, loadout create/update/rename/pin/apply/delete/defaults/protected delete-all/reload, Bonfire active ±1/±25/All/menu/shortcut/reload, local-date Eldermass startup and terminal restoration.')
finally:
    for pid,fd in children:
        try:os.kill(pid,signal.SIGKILL)
        except ProcessLookupError:pass
        try:os.waitpid(pid,0)
        except ChildProcessError:pass
        os.close(fd)
