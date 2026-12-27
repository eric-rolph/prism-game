export class Foley {
  constructor(ctx: AudioContext, output: AudioNode);
  play(id: string, amount?: number, pan?: number, rate?: number): boolean;
  stop(): void;
}
