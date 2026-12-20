// Tangent coordinates in CSS pixels, centered on the parallel-transported pilot.
// Persistent IDs are live[] indices. 12 bytes per fighter and 8 bytes
// per spatial entry use 240 MB and 160 MB respectively at 20M.
struct Packed {
  xy: u32,
  velocity: u32,
  hullFlash: u32,
}
struct Contact {
  xy: u32,
  tagRadius: u32,
}
struct Body {
  pos: vec2f,
  vel: vec2f,
  hp: f32,
  radius: f32,
  tag: u32,
  flash: f32,
}
struct Frame {
  count: u32, previous: u32, tick: u32, attacks: u32,
  dt: f32, time: f32, globe: f32, field: f32,
  shift: vec2f, viewport: vec2f,
  shake: vec2f, difficulty: f32, opacity: f32,
  seed: u32, cascade: u32, chain: u32, sampleTarget: u32,
}
struct Attack {
  start: vec2f, finish: vec2f,
  radius: f32, damage: f32, inner: f32, kind: f32,
}
@group(0) @binding(0) var<uniform> u: Frame;
@group(0) @binding(1) var<storage,read_write> live: array<Packed>;
@group(0) @binding(2) var<storage,read_write> sorted: array<Contact>;
@group(0) @binding(3) var<storage,read_write> grid: array<atomic<u32>>;
@group(0) @binding(4) var<storage,read_write> blocks: array<u32>;
@group(0) @binding(5) var<storage,read_write> report: array<atomic<u32>>;
@group(0) @binding(6) var<storage,read> weapons: array<Attack>;
@group(0) @binding(7) var<storage,read_write> masks: array<u32>;
@group(0) @binding(8) var<storage,read_write> sparks: array<atomic<u32>>;

const side = 512u;
const cells = side*side;
const tiles = 60u;
const tileCount = tiles*tiles;
const origin = vec2f(1920.);
const speedLimit = 460.;
const tau = 6.2831853;

fn hash(input:u32) -> u32 {
  var x=input;
  x=(x^(x>>16u))*0x7feb352du;
  x=(x^(x>>15u))*0x846ca68bu;
  return x^(x>>16u);
}
fn unit(h:u32)->f32 { return f32(h&0x00ffffffu)*(1./16777216.); }
// Signed normalized positions cover the grid at 0.059 px resolution.
// Twenty million IDs need 25 bits. Keep the upper seven bits for hull
// radius (0.011 px increments), independent of the HP/flash packing.
const idBits = 25u;
const idMask = (1u << idBits) - 1u;
fn position(xy:u32)->vec2f {return unpack2x16snorm(xy)*origin;}
fn radiusCode(id:u32)->u32 {return (hash(id^u.seed)>>17u)&127u;}
fn hullRadius(q:u32)->f32 {return 1.42+f32(q)*(1.34/127.);}

// HP never exceeds 43 * (1 + 2 * 1.8). Use unsigned 8.16 fixed point
// to keep small damage-over-time ticks, and 8 bits for impact brightness.
fn encode(e:Body)->Packed {
  let hp=clamp(u32(round(e.hp*65536.)),1u,0xffffffu);
  let flash=u32(round(clamp(e.flash,0.,1.)*255.));
  return Packed(pack2x16snorm(e.pos/origin),pack2x16float(e.vel),hp|(flash<<24u));
}
fn decode(raw:Packed, radius:f32, id:u32)->Body {
  let hp=f32(raw.hullFlash&0xffffffu)*(1./65536.);
  return Body(position(raw.xy),unpack2x16float(raw.velocity),hp,radius,id,f32(raw.hullFlash>>24u)/255.);
}
fn axis(v:vec2f)->vec2f {return v*inverseSqrt(max(dot(v,v),1e-7));}
fn turn(v:vec2f)->vec2f {return vec2f(-v.y,v.x);}
fn cell(p:vec2f)->vec2u {return min(vec2u((p+origin)/7.5),vec2u(side-1u));}
fn key(p:vec2f)->u32 {
  let c=cell(p);
  return c.y*side+c.x;
}
fn tileOf(p:vec2f)->u32 {
  let c=vec2u((p+origin)/64.);
  return c.y*tiles+c.x;
}

// Rotate a point on the sphere from the previous pilot frame to the new
// frame. Staying in the transported basis avoids longitude and pole seams.
fn transport(p:vec2f) -> vec2f {
  let step=length(u.shift);
  if(step<.0001){return p;}
  let along=u.shift/step;
  let a=step/u.globe;
  let r=max(.0001,length(p));
  let b=r/u.globe;
  let xy=p*(sin(b)/r);
  let x=dot(xy,along);
  let rotated=xy+along*(x*(cos(a)-1.)-cos(b)*sin(a));
  let z=cos(b)*cos(a)+x*sin(a);
  let s=max(.000001,length(rotated));
  return rotated*(u.globe*atan2(s,z)/s);
}
fn spawn(id:u32, opening:bool) -> Body {
  let genes=hash(id^u.seed);
  let a=hash(genes^(u.tick*93113u+987613u));
  let b=hash(a^17171u);
  // Spawn in moving streams around the rim with gaps between them.
  let lane=f32(b%11u);
  let arc=tau*lane/11.+u.time*.115+sin(lane*4.+u.time*.72)*.23;
  let angle=select(arc+(unit(a)-.5)*.46,unit(a)*tau,opening||b%4u==0u);
  let dir=vec2f(cos(angle),sin(angle));
  let depth=unit(hash(b));
  let range=select(.78+.215*depth, .13+.85*sqrt(depth),opening);
  let radius=hullRadius(radiusCode(id));
  let hp=(15.+unit(hash(genes))*28.)*(1.+u.difficulty*1.8);
  return Body(dir*range*u.field,-dir*106.,hp,radius,id,0.);
}

// At 20M, a single axis would require 156,250 workgroups. The dispatch
// uses equal-width rows. Only the final row can have inactive lanes.
const lanes = 128u;
fn fighterIndex(gid:vec3u, groups:vec3u)->u32 {
  return gid.x+gid.y*(groups.x*lanes);
}
@compute @workgroup_size(lanes)
fn histogram(@builtin(global_invocation_id) gid:vec3u, @builtin(num_workgroups) groups:vec3u) {
  let i=fighterIndex(gid,groups);
  if(i>=u.count){return;}
  var e:Packed;
  if(i>=u.previous){
    e=encode(spawn(i,u.previous==0u));
  } else {
    e=live[i];
    let p=transport(position(e.xy));
    e.xy=pack2x16snorm(p/origin);
    if(dot(p,p)>u.field*u.field){e=encode(spawn(i,false));}
  }
  live[i]=e;
  atomicAdd(&grid[key(position(e.xy))],1u);
}

// Exclusive scan. A block contains 256 cells. The second level scans
// four block totals per lane to cover the entire 512 by 512 grid.
var<workgroup> tmp:array<u32,256>;
fn scan(i:u32, value:u32) -> u32 {
  tmp[i]=value;
  workgroupBarrier();
  for(var stride=1u;stride<256u;stride*=2u){
    let ix=(i+1u)*2u*stride-1u;
    if(ix<256u){tmp[ix]+=tmp[ix-stride];}
    workgroupBarrier();
  }
  if(i==0u){tmp[255u]=0u;}
  workgroupBarrier();
  for(var stride=128u;stride>0u;stride/=2u){
    let ix=(i+1u)*2u*stride-1u;
    if(ix<256u){
      let a=tmp[ix-stride];
      tmp[ix-stride]=tmp[ix];
      tmp[ix]+=a;
    }
    workgroupBarrier();
  }
  return tmp[i];
}
@compute @workgroup_size(256)
fn prescan(@builtin(global_invocation_id) gid:vec3u, @builtin(local_invocation_index) lid:u32) {
  let n=atomicLoad(&grid[gid.x]);
  let start=scan(lid,n);
  atomicStore(&grid[gid.x],start);
  if(lid==255u){blocks[gid.x/256u]=start+n;}
}
@compute @workgroup_size(256)
fn scanBlocks(@builtin(local_invocation_index) lid:u32) {
  let k=lid*4u;
  let a=blocks[k];
  let b=blocks[k+1u];
  let c=blocks[k+2u];
  let d=blocks[k+3u];
  let start=scan(lid,a+b+c+d);
  blocks[k]=start;
  blocks[k+1u]=start+a;
  blocks[k+2u]=start+a+b;
  blocks[k+3u]=start+a+b+c;
}
@compute @workgroup_size(lanes)
fn scatter(@builtin(global_invocation_id) gid:vec3u, @builtin(num_workgroups) groups:vec3u) {
  let i=fighterIndex(gid,groups);
  if(i>=u.count){return;}
  let e=live[i];
  let k=key(position(e.xy));
  let dest=blocks[k/256u]+atomicAdd(&grid[k],1u);
  sorted[dest]=Contact(e.xy,i|(radiusCode(i)<<idBits));
}
fn prefix(k:u32)->u32 {
  if(k==0u){return 0u;}
  let i=k-1u;
  return blocks[i/256u]+atomicLoad(&grid[i]);
}

fn distance2(p:vec2f, a:Attack)->f32 {
  let ab=a.finish-a.start;
  let d=p-a.start;
  let t=clamp(dot(d,ab)/max(.0001,dot(ab,ab)),0.,1.);
  let delta=d-ab*t;
  return dot(delta,delta);
}

// Late volleys need at most nine 32-bit words. The header selects only
// their nonempty words. Retain the full scan for larger early-game fans.
const lethal = 0x80000000u;
var<workgroup> summary:atomic<u32>;

// One bit per attack per tile. Include half the tile diagonal, the
// maximum step (460/30 + 2.1), and the largest enemy radius.
@compute @workgroup_size(32)
fn maskAttacks(@builtin(workgroup_id) group:vec3u,@builtin(local_invocation_index) lane:u32) {
  let tile=group.x;
  let center=vec2f(f32(tile%tiles),f32(tile/tiles))*64.+32.-origin;
  let words=(u.attacks+31u)/32u;
  var covered=0u;
  for(var w=lane;w<words;w+=32u) {
    var bits=0u;
    for(var j=0u;j<32u;j++) {
      let k=w*32u+j;
      if(k>=u.attacks){break;}
      let a=weapons[k];
      let reach=a.radius+66.;
      let inner=max(0.,a.inner-66.);
      let d=distance2(center,a);
      if(d>reach*reach || d<inner*inner){continue;}
      bits|=1u<<j;

      // All possible start points are within 45.26 px of the tile center.
      // The swept hit margin covers the midpoint's displacement. Never
      // shortcut a partial tile, the hole of a ring or a pull-only well.
      // HP < 198, and disc falloff always leaves at least 45% damage.
      let needed=select(198.,441.,a.kind==1. || a.kind==4.);
      let outer=a.radius-46.;
      let hole=a.inner+46.;
      if(a.kind!=3. && a.damage>=needed && outer>=0. && d<=outer*outer
          && (a.inner<=0. || d>=hole*hole)){covered=lethal;}
    }
    masks[tileCount+tile*words+w]=bits;
    if(words<=31u && bits!=0u){covered|=1u<<w;}
  }
  if(words<=31u){
    if(covered!=0u){atomicOr(&summary,covered);}
    workgroupBarrier();
    if(lane==0u){masks[tile]=atomicLoad(&summary);}
  }
}

// Sparks retain a sample of kills for eight ticks. A Cascade kill can
// ignite another tile on the following tick, without a CPU round trip.
fn chainDamage(p:vec2f)->f32 {
  if(u.cascade==0u || u.tick%7u==0u){return 0.;}
  let q=p+u.shift;
  let first=vec2u((q+origin-31.)/64.);
  let reach=min(31.,12.+2.*f32(u.cascade)+8.*f32(u.chain));
  for(var y=0u;y<2u;y++){
    for(var x=0u;x<2u;x++){
      let t=first+vec2u(x,y);
      if(any(t>=vec2u(tiles))){continue;}
      let v=atomicLoad(&sparks[((u.tick+7u)%8u)*tileCount+t.y*tiles+t.x]);
      if(v!=0u && distance(q,unpack2x16float(v))<reach){return 40.+18.*u.difficulty;}
    }
  }
  return 0.;
}
fn replaceFighter(id:u32, tile:u32, p:vec2f)->Body {
  atomicAdd(&groupKills,1u);
  atomicStore(&sparks[(u.tick%8u)*tileCount+tile],pack2x16float(p));
  let fresh=spawn(id,false);
  live[id]=encode(fresh);
  return fresh;
}

fn simulate(i:u32)->Body {
  // The scatter is a permutation. This invocation is the sole reader
  // and writer of live[tag]. All neighbors come from the frozen snapshot.
  let sample=sorted[i];
  let id=sample.tagRadius&idMask;
  let p=position(sample.xy);
  let tile=tileOf(p);
  let words=(u.attacks+31u)/32u;
  var present=0u;
  var w=0u;
  if(words>0u && words<=31u){
    present=masks[tile];
    if((present&lethal)!=0u){return replaceFighter(id,tile,p);}
    w=countTrailingZeros(present); // 32 for an empty tile.
  }
  var e=decode(live[id],hullRadius(sample.tagRadius>>idBits),id);
  let c=cell(p);
  let lo=max(c,vec2u(1u))-1u;
  let hi=min(c+1u,vec2u(side-1u));
  var push=vec2f(0.);
  var overlap=0.;
  // Rotate the neighbor sample inside dense cells. Retain the full 96
  // candidates per row near the pilot. Always test every fighter against
  // the pilot and every overlapping weapon, even beyond the viewport.
  let broad=select(24u,10u,u.count>=2000000u);
  let limit=select(broad,96u,u.count<500000u || dot(p,p)<160.*160.);
  // Far from the pilot, four adjacent lanes can reuse the same rotating
  // window of contacts. Each still computes its own overlap and response.
  let windowSeed=select(i,i>>2u,u.count>10000000u && limit==10u);
  for(var row=lo.y;row<=hi.y;row++){
    let start=prefix(row*side+lo.x);
    let end=prefix(row*side+hi.x+1u);
    let n=end-start;
    var base=start;
    if(n>limit){base+=u32(unit(hash(windowSeed^u.tick^row)) * f32(n-limit+1u));}
    for(var j=base;j<min(end,base+limit);j++){
      let neighbor=sorted[j];
      let d=p-position(neighbor.xy);
      let d2=dot(d,d);
      let reach=e.radius+hullRadius(neighbor.tagRadius>>idBits);
      if(d2<reach*reach && j!=i){
        let dist=sqrt(max(1e-7,d2));
        let dir=select(d/dist,vec2f(select(-1.,1.,e.tag<(neighbor.tagRadius&idMask)),0.),d2<1e-7);
        push+=dir*(reach-dist);
        overlap+=reach-dist;
      }
    }
  }

  let dir=-axis(p);
  let dist=length(p);
  let genes=hash(e.tag^u.seed);
  let r=unit(genes);
  let signum=select(-1.,1.,(genes&0x10000000u)!=0u);
  let sideDir=turn(dir)*signum;
  var heading=dir;
  switch(e.tag%4u) {
    case 1u: {heading=dir+sideDir*min(1.05,dist*.004);}
    case 2u: {heading=dir*clamp((dist-98.-155.*r)*.009,-1.,1.)+sideDir;}
    case 3u: {heading=dir+sideDir*sin(3.6*u.time+r*tau)*.85;}
    default: {}
  }
  let speed=98.+r*88.+min(115.,u.difficulty*60.);
  let desired=heading*speed*(1.-min(.66,overlap*.043));
  var v=mix(e.vel,desired,1.-exp(-(2.6+r*3.)*u.dt));
  let force=push*min(1.,5./max(.001,length(push)));
  v+=force*(u.dt*120.);
  v*=min(1.,speedLimit/max(1.,length(v)));
  let next=p+v*u.dt+force*min(.42,u.dt*23.);
  let halfStep=distance(p,next)*.5;
  let center=(p+next)*.5;
  let margin=e.radius+halfStep;
  var damage=chainDamage(p);
  while(w<words && damage<e.hp){
    var bits=masks[tileCount+tile*words+w];
    while(bits!=0u && damage<e.hp){
      let k=w*32u+countTrailingZeros(bits);
      bits &= bits-1u;
      let a=weapons[k];
      let d=distance2(center,a);
      let radius=a.radius+margin;
      let inner=max(0.,a.inner-margin);
      if(d>radius*radius || d<inner*inner){continue;}
      let pull=axis(a.start-center);
      let strength=1.-.55*min(1.,sqrt(d)/max(1.,a.radius));
      if(a.kind==3.){
        v+=(pull*340.+turn(pull)*168.)*min(1.,u.dt*7.);
      } else if(a.kind==4.){
        v-=pull*320.*strength;
      }
      damage+=a.damage*select(1.,strength,a.kind==1.||a.kind==4.);
    }
    if(words<=31u){
      present &= present-1u;
      w=countTrailingZeros(present);
    } else { w++; }
  }
  e.hp-=damage;
  if(e.hp<=0.){
    return replaceFighter(e.tag,tile,p);
  } else {
    e.pos=next;
    e.flash=select(max(0.,e.flash-8.*u.dt),1.,damage>0.);
    // Swept pilot movement also covers fast dashes and low frame rates.
    let delta=next-p-u.shift;
    let pilotT=clamp(-dot(p+u.shift,delta)/max(.00001,dot(delta,delta)),0.,1.);
    if(length(p+u.shift+pilotT*delta)<6.+e.radius){
      atomicAdd(&report[1],1u);
      v=-dir*speedLimit;
    }
    e.vel=v;
    if(u.sampleTarget!=0u && (i&31u)==0u && dist>=22. && dist<990.){
      // Nearest candidate in a compact sortable word. A zero report
      // indicates that this sample had no eligible target.
      let q=vec2u(round(p)+1024.);
      atomicMax(&report[2],((1023u-u32(dist))<<22u)|(q.y<<11u)|q.x);
    }
  }
  live[e.tag]=encode(e);
  return e;
}

// Compact only visible IDs, without reading the count back to JavaScript.
// One reservation per group keeps a screen-filling blast from serializing
// millions of global atomics. Inactive tail lanes still reach both barriers.
var<workgroup> visibleCount:atomic<u32>;
var<workgroup> groupKills:atomic<u32>;
var<workgroup> visibleStart:u32;
@compute @workgroup_size(lanes)
fn advance(@builtin(global_invocation_id) gid:vec3u, @builtin(num_workgroups) groups:vec3u,
           @builtin(local_invocation_index) lane:u32){
  let i=fighterIndex(gid,groups);
  var slot=lanes;
  var id=0u;
  if(i<u.count){
    let body=simulate(i);
    id=body.tag;
    let theta=max(.00001,length(body.pos)/u.globe);
    let offset=body.pos*(sin(theta)/theta)+u.shake;
    if(all(abs(offset)<u.viewport*.5+6.)){
      slot=atomicAdd(&visibleCount,1u);
    }
  }
  workgroupBarrier();
  if(lane==0u){
    let kills=atomicLoad(&groupKills);
    if(kills>0u){atomicAdd(&report[0],kills);}
    let size=atomicLoad(&visibleCount);
    if(size>0u){visibleStart=atomicAdd(&report[4],size);}
  }
  workgroupBarrier();
  if(slot<lanes){atomicStore(&report[7u+visibleStart+slot],id);}
}

// The WebGPU canvas blends over the WebGL2 arena. Follow the same globe
// projection and shake so weapon trails and cleared lanes stay aligned.
@group(0) @binding(9) var<storage,read> ships:array<Packed>;
@group(0) @binding(10) var<storage,read> lights:array<u32>;
@group(0) @binding(11) var<storage,read> visible:array<u32>;
struct Varyings {
  @builtin(position) clip:vec4f,
  @location(0) uv:vec2f,
  @location(1) tint:vec4f,
}
fn clip(p:vec2f)->vec4f {
  let theta=max(.00001,length(p)/u.globe);
  let xy=p*(sin(theta)/theta)+u.shake;
  return vec4f(xy/u.viewport*vec2f(2.,-2.),0.,1.);
}
fn corner(i:u32)->vec2f {
  return vec2f(f32(i&1u),f32(i>>1u))*2.-1.;
}
@vertex fn fighter(@builtin(vertex_index) k:u32,@builtin(instance_index) i:u32)->Varyings{
  let id=visible[7u+i];
  let e=decode(ships[id],hullRadius(radiusCode(id)),id);
  let c=corner(k);
  let v=axis(e.vel+vec2f(.0001,0.));
  let scale=clamp(1.45-f32(u.count)*.0000015,.66,1.4);
  let local=(v*c.x+turn(v)*c.y)*e.radius*scale;
  let ink=array<vec3f,4>(vec3f(1.,.19,.18),vec3f(1.,.48,.08),vec3f(.25,.64,1.),vec3f(1.,.09,.43));
  let d=length(e.pos);
  let pigment=mix(ink[e.tag%4u],vec3f(1.,.94,.8),e.flash);
  let depth=1.-smoothstep(u.field*.74,u.field,d)*.74;
  let intensity=depth*mix(.18,1.,smoothstep(16.,60.,d))*(u.opacity+e.flash*.35);
  let pt=clip(e.pos);
  return Varyings(pt+vec4f(local/u.viewport*vec2f(2.,-2.),0.,0.),c,vec4f(pigment,intensity));
}
@fragment fn hull(o:Varyings)->@location(0) vec4f{
  let p=o.uv;
  let edge=abs(p.x+abs(p.y)*1.14-.46);
  let w=(1.-smoothstep(.12,.51,edge))*(1.-smoothstep(.38,.9,abs(p.y)));
  let halo=max(0.,1.-dot(p,p));
  let a=clamp(.37*halo+w,0.,1.)*o.tint.a;
  return vec4f((o.tint.rgb*(.78+.25*w)+.17*halo*halo)*a,a);
}

@vertex fn burst(@builtin(instance_index) i:u32,@builtin(vertex_index) k:u32)->Varyings {
  let packed=lights[i];
  if(packed==0u){return Varyings(vec4f(-2.,-2.,0.,1.),vec2f(),vec4f());}
  let age=f32((u.tick+8u-i/tileCount)%8u)/8.;
  let p=unpack2x16float(packed)-u.shift*age*8.;
  let c=corner(k);
  let size=3.+age*10.;
  let tint=mix(vec3f(1.,.97,.72),vec3f(1.,.215,.115),age);
  return Varyings(clip(p)+vec4f(c*size/u.viewport*vec2f(2.,-2.),0.,0.),c,vec4f(tint,(1.-age)*u.opacity));
}
@fragment fn flare(o:Varyings)->@location(0) vec4f{
  let p=abs(o.uv);
  let rays=max(0.,1.-min(p.x,p.y)*10.);
  let a=o.tint.a*max(0.,1.-length(p))*(.18+.66*rays);
  return vec4f(o.tint.rgb*a,a);
}
