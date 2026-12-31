// Independent of the score leaderboard so a lower-scoring run can still earn a medal.
const KEY = 'prism.coreMedals.v1';
type Best = { casts: number; parries: number; counterWin: boolean };
const goals = ['5 casts', '3 parries', 'Win with a parry'];

function count(n: unknown): number {
  return typeof n === 'number' && Number.isSafeInteger(n) && n >= 0 ? n : 0;
}

function read(): Best[] {
  let saved: unknown;
  try { saved = JSON.parse(localStorage.getItem(KEY) ?? '[]'); } catch { /* private or corrupt */ }
  return Array.from({ length: 4 }, (_, i) => {
    const row = Array.isArray(saved) ? saved[i] : null;
    return { casts: count(row?.casts), parries: count(row?.parries), counterWin: row?.counterWin === true };
  });
}

function earned(best: Best): boolean[] {
  return [best.casts >= 5, best.parries >= 3, best.counterWin];
}

export function finishMedals(core: number, casts: number, parries: number, victory: boolean) {
  const rows = read();
  const best = rows[core]!;
  const before = earned(best);
  best.casts = Math.max(best.casts, casts);
  best.parries = Math.max(best.parries, parries);
  best.counterWin ||= victory && parries > 0;
  const after = earned(best);
  const unlocked = goals.filter((_, i) => after[i] && !before[i]);
  try { localStorage.setItem(KEY, JSON.stringify(rows)); }
  catch { return 'Core medals unavailable · storage blocked'; }
  if (unlocked.length) return '◆ ' + unlocked.join(' · ');
  return after.every(Boolean) ? '◆ All three medals' : 'Next medal · ' + goals[after.indexOf(false)];
}

export function paintMedals(grid: HTMLElement, labels: string[], panel?: HTMLElement): void {
  const rows = read();
  const medals = rows.map(earned);
  let total = 0;
  medals.forEach((flags, i) => {
    const button = grid.children[i] as HTMLElement;
    const n = flags.filter(Boolean).length;
    total += n;
    button.dataset.medals = '◆'.repeat(n);
    button.title = labels[i] + ' · ' + n + '/3 medals';
    button.setAttribute('aria-description', n + ' of 3 medals. See Run records for goals.');
  });
  if (!panel) return;
  panel.innerHTML = `<h3>Core medals · ${total}/12</h3>
    <p>Finish a run to keep your best counts. Earn each medal in a single run with that core. Practice runs are unranked.</p>
    <table class="medals"><thead><tr><th>Core</th>${goals.map(g => '<th>' + g + '</th>').join('')}</tr></thead>
    <tbody>${rows.map((best, i) => {
      const values = [best.casts, best.parries, best.counterWin ? 'Won' : '—'];
      return `<tr><th>${labels[i]}</th>${medals[i]!.map((won, j) =>
        `<td>${won ? '<b aria-label="Earned">◆</b> ' : ''}${values[j]}</td>`).join('')}</tr>`;
    }).join('')}</tbody></table>`;
}
