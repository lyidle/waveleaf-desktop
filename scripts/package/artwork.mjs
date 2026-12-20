// Deterministic illustration for the empty library and tracks without artwork.
// No external images or user library content are shipped.
import {writeFileSync} from 'node:fs';
import {deflateSync, crc32} from 'node:zlib';

const n = 768;
const rows = Buffer.alloc(n * (3 * n + 1));
const clip = x => Math.max(0,Math.min(1,x));
const rgb = a => [a >> 16, (a >> 8) & 255, a & 255];
const mix = (a,b,t) => a.map((v,i)=>v+(b[i]-v)*clip(t));
const pal = stops => x => {
    let k = 0;
    while(k < stops.length - 2 && stops[k+1][0] < x)k++;
    return mix(rgb(stops[k][1]),rgb(stops[k+1][1]),(x-stops[k][0])/(stops[k+1][0]-stops[k][0]));
};
let seed = 0x43fa564;
function random() {
    seed = (Math.imul(seed,1664525)+1013904223)>>>0;
    return seed / 0x100000000;
}
const samples = Array.from({length:1024},()=>random()-.5);
function noise(x) {
    const f=x-Math.floor(x);
    const a=Math.floor(x)&1023;
    return samples[a]+(samples[(a+1)&1023]-samples[a])*f*f*(3-2*f);
}
const sky = pal([[0,0x29286c],[.22,0x5d64bc],[.374,0xa79be4],[.471,0xf5b6cf],[.54,0xffcbad],[.61,0xffefc7]]);
const water = pal([[.598,0xffceb5],[.625,0xcf9ecd],[.683,0x9683cd],[.755,0x7171c8],[.87,0x494da6],[1,0x242465]]);
const sun = rgb(0xfff5cf);
const glow = rgb(0xffcaab);
const stars = [];
for(let i=0;i<500;i++)stars.push([random(),random()*.41,random()**5*1.45+.23]);
const mountains = [
    [0xce8eaf,.598,[.39,.452,.49,.443,.49,.515,.482,.492,.434,.375,.364]],
    [0xb277a8,.601,[.465,.44,.474,.512,.498,.533,.505,.542,.483,.477,.415]],
    [0x7865aa,.605,[.391,.465,.51,.509,.54,.572,.59,.539,.506,.436,.427]],
    [0x504f92,.614,[.485,.489,.548,.56,.591,.646,.578,.56,.526,.535,.464]],
    [0x393778,.628,[.476,.551,.566,.598,.635,.75,.634,.6,.569,.521,.504]],
    [0x29265e,.652,[.526,.565,.591,.69,.75,.9,.814,.683,.603,.571,.536]],
    [0x1c1b50,.683,[.552,.616,.666,.845,.9,.9,.9,.756,.698,.64,.579]],
];
const sx=.609, sy=.331;
const data = new Float32Array(3*n*n);
function put(x,y,c,a=1) {
    if(x<0||x>=n||y<0||y>=n)return;
    const off=(Math.floor(y)*n+Math.floor(x))*3;
    for(let k=0;k<3;k++) data[off+k]+=(c[k]-data[off+k])*clip(a);
}
for(let x=0;x<n;x++){
    const u=x/n;
    const ridges=mountains.map(([color,end,points],k)=>{
        const q=10*u, t=Math.floor(q), phase=71*k;
        const h=points[t]+(points[t+1]-points[t])*(q-t)+
            .055*noise(u*12+phase)+.025*noise(u*31+phase)+.012*noise(u*70+phase)+
            .007*noise(u*170+phase)+.003*noise(u*460+phase);
        return [h,end,rgb(color)];
    });
    for(let y=0;y<n;y++){
        const v=y/n;
        const dist=Math.hypot(u-sx,v-sy);
        let color;
        if(v<.598){
            color=sky(v);
            color=mix(color,glow,.57*Math.exp(-dist*dist/.043));
            color=mix(color,sun,.55*Math.exp(-dist*dist/.011));
            color=mix(color,sun,clip((.105-dist)*n));
            // Soft, elongated cirrus clouds.
            const streak=noise(v*84+noise(u*3)*.47)+.64*noise(v*230+noise(u*4)*.7)+.2*noise(y);
            color=mix(color,sun,Math.max(0,streak-.15)*Math.exp(-((v-.405)**2)/.008)*.46);
        }else{
            const depth=clip((v-.598)/.4);
            const ripple=noise(y*1.3+noise(u*3)*.3)+noise(y*4.1+u*(45-28*depth))*.8;
            color=water(v+(.005+.018*depth)*ripple);
            const light=Math.exp(-((u-sx+.095*ripple)**2)/(.004+depth*.026));
            color=mix(color,glow,light*(1-depth*.8)*.75);
            if(Math.abs(u-sx+.08*ripple)<.05*(1-depth*.8) && ripple>.075)color=mix(color,sun,.9-depth*.62);
            color=mix(color,rgb(0xffd1d8),clip(ripple-.2)*.29);
        }
        for(const [edge,end,c] of ridges){
            if(v>=edge && v<=end){
                color=mix(c,rgb(0xf2a8ca),.23*clip((v-edge)*11));
            }else if(v>end && v<end+(end-edge)*.38){
                color=mix(color,c,.37*clip(1-(v-end)/(end-edge)*2.6));
            }
        }
        put(x,y,color);
    }
}
function circle(x,y,r,c,a=1){
    for(let j=Math.floor(y-r-1);j<=y+r+1;j++)for(let i=Math.floor(x-r-1);i<=x+r+1;i++)
        put(i,j,c,a*clip(r+.55-Math.hypot(i-x,j-y)));
}
function line(x,y,x2,y2,r,c,a=1){
    const count=Math.ceil(Math.hypot(x2-x,y2-y));
    for(let k=0;k<=count;k++)circle(x+(x2-x)*k/count,y+(y2-y)*k/count,r,c,a);
}
for(const [x,y,r] of stars){
    if(Math.hypot(x-sx,y-sy)<.118)continue;
    circle(x*n,y*n,r,sun,1-y*1.9);
    if(r>1.59){
        line(x*n-5,y*n,x*n+5,y*n,.36,sun,.55);
        line(x*n,y*n-6,x*n,y*n+6,.36,sun,.55);
    }
}
for(let b=0;b<2;b++){
    const x=125+429*b,y=173-111*b;
    for(let k=0;k<99;k++)circle(x+k*1.5,y-k*.72,1.1-k*.009,sun,(1-k/100)*.88);
    circle(x,y,2,sun);
}
for(let j=0;j<650;j++){
    let x=random()*n;const y=(.635+.36*random())*n;
    const r=random();
    line(x,y,x+r*r*60+3,y,.32+r*.24,rgb(0xece8ff),random()*.29);
}
// A small sailboat and its broken reflection.
const bx=372, by=555, navy=rgb(0x23204d);
for(let j=0;j<68;j++){
    const width=(j/68)**1.4*30;
    for(let i=0;i<width;i++)put(bx-i,by-73+j,mix(sun,glow,j/103));
    for(let i=3;i<j*.29;i++)put(bx+i,by-72+j,glow);
}
line(bx+1,by-77,bx+1,by,1,navy);
for(let j=0;j<7;j++)line(bx-32+j*1.8,by+j,bx+24-j,by+j,1,navy);
for(let j=0;j<50;j++){
    const x=random()*36-24, y=by+11+random()*49;
    line(bx+x,y,bx+x+random()*12,y,.6,random()<.24?navy:glow,.54*(1-(y-by)/65));
}
for(let y=0;y<n;y++)for(let x=0;x<n;x++){
    const noise=(random()+random()-1)*11;
    for(let k=0;k<3;k++)rows[y*(3*n+1)+1+x*3+k]=Math.max(0,Math.min(255,Math.round(data[(y*n+x)*3+k]+noise)));
}
function uint(n){const b=Buffer.alloc(4);b.writeUInt32BE(n);return b;}
function chunk(key,b){
    const content=Buffer.concat([Buffer.from(key),b]);
    return Buffer.concat([uint(b.length),content,uint(crc32(content))]);
}
const header=Buffer.concat([uint(n),uint(n),Buffer.from([8,2,0,0,0])]);
writeFileSync(new URL('../../assets/dusk.png',import.meta.url),Buffer.concat([
    Buffer.from([137,80,78,71,13,10,26,10]),chunk("IHDR",header),
    chunk("IDAT",deflateSync(rows,{level:9})),chunk("IEND",Buffer.alloc(0))
]));
