// Short stereo effects from the original Signal Arcade sessions. Times are
// seconds in the decoded recording. Each cue has gain, retrigger gap and takes.
const cuts = {
  "gem": [0.065,0.067,[[0.07,0.048],[0.188,0.048],[0.306,0.048],[0.424,0.048]]],
  "shatter": [0.097,0.083,[[0.542,0.06],[0.672,0.06],[0.802,0.06],[0.932,0.06]]],
  "streak": [0.081,0.24,[[1.062,0.09],[1.222,0.09],[1.382,0.09]]],
  "aim": [0.116,0.095,[[1.542,0.225],[1.837,0.225],[2.132,0.225]]],
  "miss": [0.088,0.085,[[2.427,0.08],[2.577,0.08],[2.727,0.08]]],
  "lock": [0.119,0.195,[[2.877,0.34]]],
  "shot": [0.098,0.13,[[3.287,0.21],[3.567,0.21],[3.847,0.21]]],
  "dash": [0.122,0.19,[[4.127,0.42],[4.617,0.304688],[4.991688,0.388729]]],
  "mine": [0.139,0.245,[[5.450417,0.41],[5.930417,0.41]]],
  "crit": [0.119,0.195,[[6.410417,0.34],[6.820417,0.34]]],
  "rift": [0.134,0.57,[[7.230417,0.49]]],
  "boss": [0.131,0.58,[[7.790417,0.82],[8.680417,0.82]]]
}

export class Foley {
  constructor(ctx, output) {
    this.ctx = ctx
    this.output = output
    this.active = new Set()
    this.turn = new Map()
    this.last = new Map()
    this.ready = this.load()
  }

  async load() {
    if (!this.ctx.decodeAudioData) return false
    try {
      const res = await fetch(new URL('./foley-c04ffc14c6.mp3', import.meta.url))
      if (!res.ok) return false
      const buffer = await this.ctx.decodeAudioData(await res.arrayBuffer())
      if (buffer.numberOfChannels !== 2 || buffer.duration < 9.5384) return false
      this.buffer = buffer
      return true
    } catch {
      // Recorded detail is optional. Keep the game's original sound intact.
      return false
    }
  }

  play(id, amount = 1, pan = 0, rate = 1) {
    const ctx = this.ctx
    if (!this.buffer || ctx.state !== 'running' || this.active.size >= 6 ||
        !(amount > 0) || !Object.hasOwn(cuts, id)) return false
    const [level, gap, takes] = cuts[id]
    const now = ctx.currentTime
    if (now - this.last.get(id) < gap) return false

    // Never feed audio choices back into the game's random stream.
    const index = this.turn.get(id) || 0
    const [start, length] = takes[index]
    let src, gain, position
    const release = () => {
      this.active.delete(src)
      src?.disconnect()
      gain?.disconnect()
      position?.disconnect()
    }
    try {
      src = ctx.createBufferSource()
      src.buffer = this.buffer
      src.playbackRate.value = Math.max(0.72, Math.min(1.35, rate))
      gain = ctx.createGain()
      gain.gain.value = level * Math.min(amount, 1.5)
      src.connect(gain)
      if (pan && ctx.createStereoPanner) {
        position = ctx.createStereoPanner()
        position.pan.value = Math.max(-1, Math.min(1, pan))
        gain.connect(position)
      }
      ;(position || gain).connect(this.output)
      src.onended = release
      this.active.add(src)
      src.start(now, start, length)
      this.turn.set(id, (index + 1) % takes.length)
      this.last.set(id, now)
      return true
    } catch {
      release()
      return false
    }
  }

  stop() {
    for (const src of this.active) {
      try { src.stop() } catch {}
      src.onended?.()
    }
    this.last.clear()
  }
}
