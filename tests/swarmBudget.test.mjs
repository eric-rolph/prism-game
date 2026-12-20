import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { MAX_SWARM, SwarmBudget, deferSwarmFrame, poolSize } from '../web/src/swarmBudget.ts';

function hold(budget, seconds, fps, backlog = 0, quality = 'high') {
  let current;
  for (let i = 0; i < seconds * fps; i++) {
    current = budget.sample(1 / fps, 1800, false, quality, backlog);
  }
  return current;
}

describe('Independent swarm pressure', () => {
  it('only paces early frames with outstanding work above ten million', () => {
    assert.equal(deferSwarmFrame(10_000_000, 2, 1 / 165), false);
    assert.equal(deferSwarmFrame(MAX_SWARM, 0, 1 / 165), false);
    assert.equal(deferSwarmFrame(MAX_SWARM, 1, 1 / 165), true);
    for (const hz of [60, 90, 120, 144, 165, 240, 360]) {
      let ticks = 1;
      while (ticks <= hz && deferSwarmFrame(MAX_SWARM, 6, ticks / hz)) ticks++;
      assert.ok(ticks / hz <= 1 / 60);
      if (hz <= 120) assert.equal(ticks, 1);
    }
    assert.equal(deferSwarmFrame(MAX_SWARM, 12, .5), false);
  });

  it('recognizes display jitter at low density without masking real congestion', () => {
    const budget = new SwarmBudget();
    let count = 0;
    for (let i = 0; i < 3600; i++) {
      count = budget.sample(i % 5 ? 1 / 144 : 1 / 40, 1800, false, 'high', 1);
    }
    assert.ok(count >= 1_000_000);
    assert.ok(hold(budget, 2, 48, 6) < count / 2);
  });

  it('grows in bounded increments and can release the high-water allocation', () => {
    assert.equal(poolSize(512), 8192);
    assert.equal(poolSize(2_097_153), 2_500_000);
    assert.equal(poolSize(4_000_001), 4_500_000);
    assert.equal(MAX_SWARM, 20_000_000);
    for (let capacity = 5_000_000; capacity <= 10_000_000; capacity += 500_000) {
      assert.equal(poolSize(capacity - 499_999), capacity);
      assert.equal(poolSize(capacity), capacity);
    }
    for (let capacity = 11_000_000; capacity <= MAX_SWARM; capacity += 1_000_000) {
      assert.equal(poolSize(capacity - 999_999), capacity);
      assert.equal(poolSize(capacity), capacity);
    }
    assert.equal(poolSize(MAX_SWARM + 1), MAX_SWARM);
    assert.ok(poolSize(2 * 100_000) < 500_000);
  });

  it('starts practice with a crowd, honors quality, and resets normal runs', () => {
    const budget = new SwarmBudget();
    budget.reset(true);
    assert.ok(budget.sample(.016, 1740, false, 'high', 0) >= 100_000);
    assert.equal(budget.sample(.016, 1740, false, 'reduced', 0), 25_000);
    budget.reset();
    assert.equal(budget.sample(.016, 0, false, 'high', 0), 2_000);
  });

  it('cuts a stalled twenty-million dispatch quickly but tolerates an isolated stall', () => {
    const budget = new SwarmBudget();
    const peak = hold(budget, 12, 120);
    assert.equal(peak, MAX_SWARM);
    assert.equal(hold(budget, .125, 8), peak);
    assert.equal(hold(budget, 1, 120), peak);
    assert.ok(hold(budget, 1, 8) < 1_000_000);
  });

  it('backs off within half a second at extreme density and restores load in steps', () => {
    const budget = new SwarmBudget();
    hold(budget, 11, 120);
    const down = hold(budget, .55, 50);
    assert.ok(down < MAX_SWARM * .92);
    const recovering = hold(budget, .95, 120);
    assert.ok(recovering < MAX_SWARM);
    assert.equal(hold(budget, 5, 120), MAX_SWARM);
  });

  it('recovers after a rough startup on fast hardware and reacts to repeated stalls', () => {
    const budget = new SwarmBudget();
    hold(budget, 1, 40);
    assert.ok(hold(budget, 15, 145) >= 5_000_000);
    assert.ok(hold(budget, 3, 145) >= 10_000_000);
    assert.equal(hold(budget, 3, 145), MAX_SWARM);
    assert.equal(hold(budget, .5, 2), MAX_SWARM);
    assert.ok(hold(budget, 1.5, 2) < MAX_SWARM / 4);
  });

  for (const limit of [20_000_000, 10_000_000]) {
    it(`preserves the first 20 minutes then holds ${limit / 1e6}M through all five duels at 60 Hz`, () => {
      const budget = new SwarmBudget(limit);
      let previous = 0;
      for (let i = 0; i <= 1900 * 60; i++) {
        const time = i / 60;
        const current = budget.sample(1 / 60, time, false, 'high', 1);
        assert.ok(Number.isInteger(current) && current >= previous && current <= limit);
        if (i === 0) assert.equal(current, 2_000);
        if (time === 90) assert.equal(current, 100_000);
        if (time === 780 || time === 900) assert.equal(current, 400_000);
        if (time === 1050) assert.equal(current, 1_200_000);
        if (time === 1200) assert.equal(current, 2_000_000);
        if (time > 1200 && time < 1500) {
          const framesSince20 = i - 1200 * 60;
          const rise = Math.round(framesSince20 * (limit - 2_000_000) / (300 * 60));
          assert.equal(current, 2_000_000 + rise);
        }
        if (time >= 1500) assert.equal(current, limit);
        previous = current;
      }
    });
  }

  it('handles a busy 165 Hz pipeline throughout Rush without entering Endless', () => {
    const budget = new SwarmBudget();
    for (let i = 0; i <= 180 * 165; i++) {
      const time = i / 165;
      const current = budget.sample(1 / 165, time, true, 'high', 3);
      if (time === 45) assert.equal(current, 100_000);
      if (time >= 165) assert.equal(current, 400_000);
    }
    assert.equal(budget.sample(1 / 165, 1200, true, 'high', 2), 400_000);
  });

  it('ignores pause gaps, moderate clock jitter and isolated long frames', () => {
    const budget = new SwarmBudget();
    const peak = hold(budget, 11, 60);
    assert.equal(peak, MAX_SWARM);
    for (const dt of [0, -1, 3, .11, ...Array(150).fill([.016, .0174]).flat()]) {
      assert.equal(budget.sample(dt, 1800, false, 'high', 1), peak);
    }
  });

  it('responds to sustained late frames even when the average rate exceeds 60', () => {
    const budget = new SwarmBudget();
    const peak = hold(budget, 11, 120);
    let previous = peak;
    for (let i = 0; i < 240; i++) {
      const next = budget.sample(i % 5 ? 1 / 120 : 1 / 40, 1800, false, 'high', 1);
      assert.ok(next >= previous * .97);
      previous = next;
    }
    assert.ok(previous < peak * .8);
  });

  it('backs off on a growing GPU queue and waits before probing again', () => {
    const budget = new SwarmBudget();
    const peak = hold(budget, 11, 120);
    const pressured = hold(budget, 2, 120, 6);
    assert.ok(pressured < peak / 2);
    const low = hold(budget, 1, 120);
    assert.ok(low <= pressured);
    const recovered = hold(budget, 2, 120);
    assert.ok(recovered > low && recovered < peak);
  });

  it('recovers the full gauntlet after congestion on a 60 Hz device', () => {
    const budget = new SwarmBudget();
    assert.equal(hold(budget, 11, 60), MAX_SWARM);
    const cut = hold(budget, 2, 60, 6);
    assert.ok(cut < MAX_SWARM / 2);
    const settled = hold(budget, 1, 60);
    assert.ok(settled <= cut);
    const probing = hold(budget, 5, 60);
    assert.ok(probing > settled && probing < MAX_SWARM);
    assert.equal(hold(budget, 35, 60), MAX_SWARM);
    assert.equal(budget.sample(1 / 60, 1800, false, 'balanced', 1), 100_000);
    assert.equal(budget.sample(1 / 60, 1800, false, 'reduced', 1), 25_000);
  });

  it('honors the ten-million adapter limit after queue recovery and practice resets', () => {
    const limit = 10_000_000;
    const budget = new SwarmBudget(limit);
    assert.equal(hold(budget, 10, 60), limit);
    assert.ok(hold(budget, 2, 60, 6) < limit / 2);
    assert.equal(hold(budget, 40, 60), limit);
    budget.reset(true);
    assert.equal(hold(budget, 12, 120), limit);
    budget.reset();
    assert.equal(hold(budget, 10, 60), limit);
  });

  it('can fall back to hundreds, then start a new run without stale pressure', () => {
    const budget = new SwarmBudget();
    hold(budget, 11, 60);
    const floor = hold(budget, 16, 30);
    assert.ok(floor > 0 && floor < 1_000);
    budget.reset();
    assert.equal(budget.sample(1 / 60, 0, false, 'high', 0), 2_000);
    assert.equal(hold(budget, 11, 60), MAX_SWARM);
  });

  it('keeps probes small when a 60 Hz device can only sustain a few thousand', () => {
    const budget = new SwarmBudget();
    let count = 2_000;
    let elapsed = 0;
    let slow = 0;
    while (elapsed < 120) {
      const dt = count <= 5_000 ? 1 / 60 : 1 / 30;
      elapsed += dt;
      if (elapsed > 10 && dt > .018) slow += dt;
      count = budget.sample(dt, 1200, false, 'high', 0);
    }
    assert.ok(slow < 110 * .08);
    assert.ok(count > 2_000);
  });

  it('honors explicit graphics limits and ramps up smoothly on a switch back', () => {
    const budget = new SwarmBudget();
    assert.equal(hold(budget, 10, 60, 1, 'balanced'), 100_000);
    assert.equal(hold(budget, 1, 60, 1, 'reduced'), 25_000);
    const high = budget.sample(1 / 60, 1200, false, 'high', 0);
    assert.ok(high > 25_000 && high < 26_000);
  });
});
