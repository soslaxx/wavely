#version 330 core
in vec2 uv;
out vec4 outColor;
uniform vec4 effects; // phase, mode, intensity, radius
uniform vec4 geom; // size and pointer
uniform vec3 first,second;
float noise(vec2 p) { return fract(52.982 * fract(dot(p,vec2(.06711056,.00583715)))); }
float glow(float d,float s){return exp(-d*d*s);}
void main(){
 vec2 p=vec2(uv.x,1.-uv.y);
 vec2 q=abs((p-.5)*geom.xy)-geom.xy*.5+effects.w;
 float edge=length(max(q,0.))+min(max(q.x,q.y),0.)-effects.w;
 if(edge>0.)discard;
 float t=effects.x, x=p.x,y=p.y;
 vec3 col;
 if(effects.y>1.5){
 vec2 a=vec2(.18+.13*sin(t),.27+.11*cos(t));
 vec2 b=vec2(.88+.17*cos(t),.68+.21*sin(t));
 vec3 cool=max(vec3(.01),first*1.52-second*.60);
 vec3 warm=max(vec3(.01),second*1.48-first*.62);
 col=vec3(.038,.041,.054)+.42*cool*glow(length(p-a),3.7)+.40*warm*glow(length(p-b),4.);
 col*=1.1-.43*y;
 }else{
 float u=x+.013*sin(9.*x+t)+.008*cos(t*2.-7.*x);
 float wave=.59+.135*sin(6.7*u+t)+.075*cos(12.*u-t)+.048*sin(18.*u+t*2.);
 wave+=.028*(geom.w-.5)*glow(x-geom.z,20.);
 float freq=geom.x/23.;
 float blade=fract(u*freq);
 float bars=pow(blade,.8)*(1.-smoothstep(.76,1.,blade));
 float fine=.5+.5*cos(u*freq*6.283);
 float d=y-wave+.082*(bars-.4)+.03*sin(floor(u*freq)*2.31+t*2.);
 vec3 sky=mix(vec3(.065,.19,.86),vec3(.08,.61,1.),smoothstep(-.1,.56,y+.14*sin(x*6.+t)));
 sky=mix(sky,vec3(.40,.16,1.),.55*smoothstep(.35,1.,x+.23*cos(t)));
 sky+=vec3(.06,.18,.2)*glow(length(p-vec2(.16+.12*cos(t),.33)),13.);
 vec3 pink=mix(vec3(.55,.09,.91),vec3(1.,.19,.71),.58+.42*sin(x*8.-t+y*2.));
 col=mix(sky,pink,smoothstep(-.16,.19,d));
 col+=vec3(.34,.24,.21)*glow(d,46.)*(.75+bars*.55);
 col+=vec3(.12,.14,.15)*(bars-.28)*glow(d,9.)+vec3(.035)*fine*glow(d,4.);
 col+=vec3(.14,.035,.15)*effects.z*glow(d,14.);
 col*=1.-.19*smoothstep(.62,1.,y);
 float focus=glow((x-.5)*min(1.7,geom.x/1050.),10.)*glow(y-.47,18.);
 col=mix(col,vec3(.09,.12,.43),.40*focus);
 if(effects.y>.5){
 float h=.8+.14*sin(x*8.+t)+.05*cos(x*15.-t*2.);
 col=vec3(.075,.078,.09)+vec3(.95,.055,.70)*smoothstep(h-.25,h+.2,y+.13*bars)*(.65+.4*bars);
 }
 }
 col+=(noise(gl_FragCoord.xy)-.5)*.014;
 outColor=vec4(col,1.)*min(1.,-edge+0.5);
}
