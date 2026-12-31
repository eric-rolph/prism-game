import './lobby.css';

export const MODES = {
  rush: { name: 'Rift Rush', duration: '3 min', detail: 'Link three gates. Chase the star for a laser.' },
  blitz: { name: 'Boss Blitz', duration: '6 bosses', detail: '30s to start. Earn 12s per win.' },
  classic: { name: 'Classic', duration: '15 min', detail: 'Survive 15 minutes to unlock Endless.' },
  daily: { name: 'Daily', duration: '15 min', detail: 'One shared seed for everyone, refreshed at midnight UTC.' },
};
export type Mode = keyof typeof MODES;

// The four shapes echo the loadouts. Their center facets stay bright at phone size.
const emblems = [
  `<circle r="21" stroke-width="2.5" stroke-dasharray="25 8" stroke-dashoffset="-4"/>
   <path d="M0-30v15M0 15v15M-30 0h15M15 0h15" stroke-width="2.4"/>
   <path d="M0-12 10 0 0 12-10 0Z" fill="currentColor"/><path d="M0-12 3 1-10 0Z" fill="white"/>
   <path d="M0 12 3 1 10 0Z" fill="#1750bc"/>`,
  `<path d="M24-26 7 8-10 14-7-3Z" fill="currentColor"/><path d="m24-26-34 40 3-17Z" fill="#fff"/>
   <path d="M-12 8-27 25-9 14ZM-24 8-16-7 6-20Z" fill="currentColor"/>
   <path d="M-2 22 15 8 21-8Z"/>`,
  `<path d="M-24-12 0-29 24-12 0-19Z M-25 14-22-8-16 8 0 28Z M25 14 22-8 16 8 0 28Z" fill="currentColor"/>
   <path d="M0-17 6-6 18-1 6 5 0 19-6 5-18-1-6-6Z" fill="currentColor"/>
   <path d="M0-17 0 0-18-1-6-6ZM0 0 18-1 6 5 0 19Z" fill="white"/>`,
  `<g stroke-width="2.5"><path d="M0-24 22 13H-22ZM-18-9 0 24 18-9Z"/>
   <path d="M0-24V0L-22 13M0 0 22 13"/></g>
   <g fill="currentColor"><circle cy="-23" r="6"/><circle cx="21" cy="13" r="6"/><circle cx="-21" cy="13" r="6"/></g>
   <path d="M0-9 7 0 0 9-7 0Z" fill="#fff"/>`,
];

export const coreIcon = (id: number): string =>
  `<svg aria-hidden="true" viewBox="-33 -33 66 66" stroke="currentColor" fill="none" stroke-linejoin="round">${emblems[id]}</svg>`;

export function setupDialogs(showRecords: (panel: HTMLElement) => void): HTMLDialogElement {
  const dialog = document.querySelector<HTMLDialogElement>('#lobby-dialog')!;
  const title = dialog.querySelector('h2')!;
  for (const [id, label] of Object.entries({ controls: 'How to play', settings: 'Settings', records: 'Run records' })) {
    document.getElementById(id)!.onclick = () => {
      title.textContent = label;
      dialog.querySelectorAll<HTMLElement>('[id$="-panel"]').forEach(panel => {
        panel.hidden = panel.id !== id + '-panel';
        if (id === 'records' && !panel.hidden) showRecords(panel);
      });
      dialog.showModal();
      dialog.scrollTop = 0;
    };
  }
  document.getElementById('close-dialog')!.onclick = () => dialog.close();
  dialog.onclick = e => {
    if (e.target !== dialog) return;
    const r = dialog.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialog.close();
  };
  dialog.querySelectorAll<HTMLButtonElement>('[data-toggle]').forEach(btn => {
    btn.onclick = () => document.getElementById(btn.dataset.toggle!)!.click();
  });
  return dialog;
}

export function syncLobbySettings(): void {
  document.querySelectorAll<HTMLButtonElement>('[data-toggle]').forEach(btn => {
    const label = document.getElementById(btn.dataset.toggle!)!.textContent!;
    btn.querySelector('strong')!.textContent = label.split(': ').pop()!;
  });
}

// Independent, pointer-reactive dust. No WebGL passes while the menu is open.
export function starfield() {
  const canvas = document.querySelector<HTMLCanvasElement>('#stardust')!;
  const ctx = canvas.getContext('2d')!;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const stars = Array.from({ length: 180 }, () => ({
    x: Math.random(), y: Math.random(), z: Math.random(), phase: Math.random() * 6.28,
  }));
  let prev = 0, dx = 0, dy = 0;
  return (now: number, offset: [number, number]) => {
    if (now - prev < 1000 / 30 || reduce.matches) return;
    prev = now;
    const w = innerWidth, h = innerHeight;
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    ctx.clearRect(0, 0, w, h);
    dx += (offset[0] * .045 - dx) * .08;
    dy += (offset[1] * .045 - dy) * .08;
    for (const s of stars) {
      const x = s.x * w + s.z * dx;
      const y = ((s.y * h - now * (.001 + .007 * s.z)) % h + h) % h + s.z * dy;
      const r = .45 + s.z ** 4 * 1.25;
      ctx.globalAlpha = .15 + .65 * (1 + Math.sin(now * .0016 + s.phase)) * .5;
      ctx.fillStyle = s.phase > 4 ? '#97eeff' : '#d3c4ff';
      ctx.fillRect(x, y, r, r);
      if (s.z > .96) {
        ctx.globalAlpha *= .42;
        ctx.fillRect(x-3, y+.5, 8, .85);
        ctx.fillRect(x+.5, y-3, .85, 8);
      }
    }
  };
}
