// Source drawing for the print-and-ID launcher. Run from project root with Node + sharp.
const sharp = require('sharp');
const fs = require('node:fs');
const palette = {
  graphite:['424650','232730','11141a'],
  blue:['279aff','1255ea','001c94'], violet:['a775ff','6733d6','351078'],
  jade:['25c8ad','00857a','004335'], coral:['ff8266','d53b41','82102d'],
  amber:['ffb43f','ee710b','983503'], rose:['f786c8','c4267b','700536'],
  cyan:['43d5ea','038db3','003f64']
};
const res='android/app/src/main/res/';
const gradient=(id,colors,dir='x2="0" y2="1"')=>
  '<linearGradient id="'+id+'" '+dir+'>'+colors.map(([pos,c])=>'<stop offset="'+pos+'" stop-color="#'+c+'"/>').join('')+'</linearGradient>';
const horizontal='x2="1" y2="0"';
const defs=[
  gradient('paper',[[0,'f5f6fc'],[.4,'ffffff'],[.87,'edf0fa'],[1,'a1a6bc']]),
  gradient('edge',[[0,'abb0c2'],[.1,'f5f5fc'],[.31,'cbd0e5'],[.5,'f2f4ff'],[.8,'c9d0e4'],[.92,'f6f8ff'],[1,'8d91a7']],horizontal),
  gradient('top',[[0,'b4b9ce'],[.26,'e1e3f1'],[.67,'f4f6ff'],[1,'bbbfd6']]),
  gradient('face',[[0,'eef0fa'],[.09,'d7daea'],[.55,'bfc3d7'],[.85,'a5a8bc'],[.98,'74778b'],[1,'50556b']]),
  gradient('sides',[[0,'4b4e61'],[.012,'969cb0'],[.035,'f2f6ff'],[.09,'bec2d3'],[.5,'edf0ff'],[.9,'bec2d3'],[.965,'f5f6fc'],[.99,'8a8c9f'],[1,'555665']],horizontal),
  gradient('slot',[[0,'0e0e14'],[.35,'1a1b20'],[.93,'42414c'],[1,'585967']]),
  gradient('card',[[0,'80601b'],[.065,'d89412'],[.19,'ffc842'],[.47,'ffdc78'],[.71,'ffe392'],[.92,'ffcf46'],[1,'ffbb18']]),
].join('');
const face='M97 204H431Q464 204 464 241V358Q464 399 425 399H103Q64 399 64 358V241Q64 204 97 204Z';
const card='M161 344H367Q375 344 378 353L402 444Q405 464 382 464H146Q123 464 126 444L150 353Q153 344 161 344Z';
const svg=(name,layer=false)=>{
 const colors=palette[name];
 return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${layer?864:512}" height="${layer?864:512}" viewBox="${layer?'-132 -132 792 792':'0 0 528 528'}">
 <defs>
 ${defs}
 ${gradient("bg",[[0,colors[0]],[.54,colors[1]],[1,colors[2]]],'x1=".29" y1="0" x2=".64" y2="1"')}
 <filter id="shadow" x="-50%" y="-90%" width="200%" height="300%"><feGaussianBlur stdDeviation="15"/></filter>
 <filter id="soft" x="-50%" y="-90%" width="200%" height="300%"><feGaussianBlur stdDeviation="4"/></filter>
 <radialGradient id="led" cx=".42" cy=".38"><stop stop-color="#ffffd4"/><stop offset=".62" stop-color="#ffdc4a"/><stop offset="1" stop-color="#ff8600"/></radialGradient>
 <clipPath id="case"><path d="${face}"/></clipPath>
 </defs>
 ${layer?'':'<path fill="url(#bg)" d="M0 0h528v528H0z"/>'}
 <g transform="translate(264 264) scale(${layer?.902:1}) translate(-264 -264)">
 <path fill="#050611" d="${face}" opacity=".56" transform="translate(0 12)" filter="url(#shadow)"/>
 <path d="M64 251Q64 232 78 212L95 186Q104 171 122 171H406Q424 171 433 186L450 212Q464 232 464 251Z" fill="url(#edge)"/>
 <path d="M73 224L100 184Q107 173 123 173H405Q421 173 428 184L455 224Z" fill="url(#top)"/>
 <rect x="124" y="173" width="280" height="24" rx="10" fill="#787c90" opacity=".55" filter="url(#soft)"/>
 <rect x="130" y="173" width="268" height="21" rx="8" fill="#4b4d5c"/>
 <rect x="144" y="77" width="240" height="118" rx="9" fill="url(#paper)" stroke="#fdfdff" stroke-width="1"/>
 <rect x="144" y="165" width="240" height="29" fill="url(#paper)"/>
 <path d="M145 90V186M383 91V186" stroke="white" opacity=".9" stroke-width="1.8"/>
 <rect x="119" y="192" width="290" height="10" rx="5" fill="#afb3c8" filter="url(#soft)"/>
 <path d="${face}" fill="url(#face)"/>
 <path d="${face}" fill="url(#sides)" opacity=".48"/>
 <g clip-path="url(#case)">
  <rect x="85" y="201" width="358" height="10" rx="5" fill="#fff" opacity=".98" filter="url(#soft)"/>
  <path d="M65 242Q65 205 103 205H425Q463 205 463 242" stroke="#ffffff" fill="none" stroke-width="2.5" opacity=".8"/>
  <rect x="117" y="294" width="294" height="161" rx="28" fill="#f7f9ff" filter="url(#soft)"/>
  <rect x="120" y="295" width="288" height="145" rx="26" fill="url(#slot)"/>
  <rect x="121" y="296" width="286" height="142" rx="25" fill="none" stroke="#17171d" stroke-width="3"/>
 </g>
 <circle cx="415" cy="258" r="19" fill="#ffaa00" opacity=".42" filter="url(#soft)"/>
 <circle cx="415" cy="258" r="12" fill="url(#led)" stroke="#e08100" stroke-width="1.1"/>
 <path d="${card}" fill="#080812" opacity=".68" transform="translate(0 10)" filter="url(#shadow)"/>
 <path d="${card}" fill="url(#card)" stroke="#f6c549" stroke-width="1.5"/>
 <path d="M128 452Q129 462 147 462H381Q397 462 400 452" fill="none" stroke="#fff0ae" stroke-width="3"/>
 <g fill="#49321a">
  <ellipse cx="201" cy="387" rx="20" ry="17"/>
  <path d="M164 430Q171 404 201 405Q231 405 237 430Q238 435 231 435H170Q163 435 164 430Z"/>
  <rect x="256" y="377" width="90" height="12" rx="6"/>
  <rect x="256" y="405" width="93" height="12" rx="6"/>
 </g>
 </g></svg>`);
};
(async()=>{
 await sharp(svg('graphite',true)).png().toFile(res+'drawable-nodpi/printer_id.png');
 for(const [name,[a,b,c]] of Object.entries(palette)){
   await sharp(svg(name)).png().toFile('assets/icons/'+name+'.png');
   fs.writeFileSync(res+'drawable/tint_'+name+'.xml',`<shape xmlns:android="http://schemas.android.com/apk/res/android" android:shape="rectangle">
    <gradient android:angle="270" android:startColor="#${a}" android:centerColor="#${b}" android:endColor="#${c}" />
</shape>\n`);
   fs.writeFileSync(res+'mipmap-anydpi-v26/icon_'+name+'.xml',`<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/tint_${name}" />
    <foreground android:drawable="@drawable/printer_id" />
</adaptive-icon>\n`);
 }
})();
