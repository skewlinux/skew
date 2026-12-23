const fs=require('fs'),{createCanvas,Path2D}=require('@napi-rs/canvas'),SCALE=+(process.env.SCALE||1),OUT=process.env.OUT||'skew',canvas=createCanvas(640*SCALE,448*SCALE),paths=[...fs.readFileSync('skew-bird.svg','utf8').matchAll(/ d="([^"]+)"/g)].map(x=>x[1]);
const letters=[...fs.readFileSync("skew-wordmark.svg","utf8").matchAll(/ d="([^"]+)"/g)].map(x=>new Path2D(x[1]));
 let c=canvas.getContext('2d'),shapes=paths.map(d=>new Path2D(d));
 let clamp=x=>Math.min(1,Math.max(0,x)), smooth=x=>(x=clamp(x),x*x*(3-2*x));
 const frame=i=>{
 c.setTransform(1,0,0,1,0,0);c.clearRect(0,0,canvas.width,canvas.height);c.setTransform(SCALE,0,0,SCALE,0,0);
 const t=i/50;
 function piece(j,delay,dx,dy,a,cx,cy){
 let u=clamp((t-delay)/1.12),q=1-u,
 r=q*q*(1-2.23*u),k=Math.sin(Math.PI*u)*q;
 c.save();c.globalAlpha=smooth(u*2.6);
 c.translate(320+dx*r,174+dy*r-34*k+9*q);
 c.scale(.181,.181);c.translate(cx-627,cy-627);c.rotate(a*r);c.translate(-cx,-cy);
 c.fillStyle='#ffb547';c.fill(shapes[j]);c.restore()
 }
 piece(1,.02,-230,90,-.55,850,510);
 piece(0,.15,-208,-118,-1.03,490,470);
 piece(2,.27,-195,145,.65,605,818);
 for (let j=0;j<4;j++){
   let u=clamp((t-.84-.072*j)/.62), ease=1-(1-u)**3;
   c.save();c.globalAlpha=smooth(u*1.5);
   c.translate(320-81-10*(1-ease),271+20*(1-ease)-2*Math.sin(Math.PI*u));
   c.scale(.45,.45);c.translate(21,0);c.transform(1,0,-Math.tan(Math.PI/18),1,0,0);
   c.fillStyle='#fff4df';c.fill(letters[j],'evenodd');c.restore();
 }
 for(let j=0;j<3;j++){
 let f=(1+Math.cos(2*Math.PI*((t-1.8)/1.6-j*.155)))/2;
 c.globalAlpha=smooth((t-1.36)/.44)*(.22+.78*f**3);
 c.beginPath();c.arc(302+j*18,366-4*f**3,3.8,0,7);c.fillStyle='#ffb547';c.fill();
 }
 c.globalAlpha=1;return canvas.toBuffer("image/png");}
for(let i=0;i<170;i++)fs.writeFileSync(OUT+"/f"+i+".png",frame(i));
