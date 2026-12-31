import {test} from 'node:test';
import assert from 'node:assert/strict';
import {validBlitz, blitzResult, createBlitzHud, splitTable} from '../web/src/blitz.ts';

function harness() {
  const state = {left:30, kills:0, hp:88, time:0, elapsed:0, parries:0, trades:0};
  const g = {timer:()=>state.time, blitz_elapsed:()=>state.elapsed, blitz_left:()=>state.left, hp:()=>state.hp,
    is_victory:()=>state.kills===6, boss_kills_count:()=>state.kills,
    blitz_refunds:()=>state.parries, blitz_trades:()=>state.trades, blitz_split:i=>[8.25,10,11,15,18,19][i]};
  return {g,state};
}

test('time expiry is distinct from destruction and a final buzzer win', () => {
  const {g,state} = harness();
  state.left = 0;
  assert.equal(blitzResult(g).timeout, true);
  state.hp = 0;
  assert.equal(blitzResult(g).timeout, false);
  state.hp = 3;
  state.kills = 6;
  const result = blitzResult(g);
  assert.equal(result.timeout,false);
  assert.equal(validBlitz(result,6),true);
  assert.equal(validBlitz(result,2),false);
  for (const change of [{left:-1},{left:Infinity},{splits:[1,1,1,1,1,'<b>']},{trades:6},{trades:-1},{refunds:19},{refunds:-1},{timeout:0}]) {
    assert.equal(validBlitz({...result,...change},6),false);
  }
});

test('split comparison only shows fights completed in both attempts', () => {
  const {g,state} = harness();
  state.kills=3;
  const result=blitzResult(g);
  const html=splitTable(result,{...result,splits:[10,8]});
  assert.match(html,/faster">-1.75/);
  assert.match(html,/slower">\+2.00/);
  assert.equal((html.match(/<em /g)??[]).length,2);
  assert.equal((html.match(/<svg /g)??[]).length,6);
  assert.equal((html.match(/<b>—/g)??[]).length,3);
});

test('clock, duel markers and time rewards stay in sync through restart', () => {
  const {g,state}=harness();
  const node=()=>({style:{setProperty(){}},classList:{
    toggle(key,on){this[key]=on},remove(key){this[key]=false}}});
  const track={children:Array.from({length:6},node)};
  const note={},hud=node(),pace=node();
  globalThis.document={getElementById:id=>({'blitz-note':note,'blitz-track':track,'blitz-pace':pace,hud})[id]};
  const ui=createBlitzHud();
  ui.reset(true,{splits:[8.75,6]});
  assert.equal(ui.update(g),'30.0');
  assert.equal(track.children[0].classList.current,true);
  assert.match(pace.textContent,/relays/);
  state.elapsed=7.9;
  ui.update(g);
  assert.match(pace.textContent,/7.9s.*8.75s/);
  assert.equal(pace.classList.behind,false);
  state.kills=1; state.time=14;
  ui.update(g);
  assert.equal(track.children[0].classList.cleared,true);
  assert.equal(track.children[1].classList.current,true);
  assert.match(note.textContent,/8.25s .*· \+12s/);
  assert.match(note.textContent,/-0.50s/);
  assert.equal(pace.classList.behind,true);
  state.time=16; state.parries=1; state.left=.01;
  assert.equal(ui.update(g),'0.1');
  assert.equal(hud.classList['blitz-low'],true);
  assert.match(note.textContent,/Parry/);
  state.trades=1;
  ui.update(g);
  assert.match(note.textContent,/Relic traded · \+3s/);
  ui.reset(false);
  assert.equal(note.hidden,true);
  assert.equal(hud.classList.blitz,false);
  assert.equal(hud.classList['blitz-low'],false);
  delete globalThis.document;
});
