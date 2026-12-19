// Standalone effects for popups and discovery cards.
// The original mix program is included verbatim before this pass.
uniform sampler2D backdrop;
uniform vec4 mixStyle;

void main() {
    float kind = effects.y;
    if (kind >= 0. && kind < 2.5) {
        music();
        return;
    }
    vec2 p = vec2(uv.x, 1.-uv.y);
    vec2 q = abs((p-.5)*geom.xy)-geom.xy*.5+effects.w;
    float edge = length(max(q,0.))+min(max(q.x,q.y),0.)-effects.w;
    if (edge>0.) discard;
    if (kind > 2.5) {
        vec3 col = vec3(0.);
        float weight = 0.;
        for (int j=-2; j<=2; j++) for (int i=-2; i<=2; i++) {
            vec2 offset = vec2(i,j);
            float w = exp(-dot(offset,offset)*.25);
            col += w*texture(backdrop,uv+offset*effects.x/geom.xy).rgb;
            weight += w;
        }
        outColor = vec4(col/weight, 1.);
        return;
    }
    float t = effects.x;
    float blade = fract(p.x*19.);
    float x = p.x - blade / 19.;
    float wave = .59+.14*sin(x*5.+t)+.07*cos(x*8.-t)+.10*(blade-.5);
    float d = p.y-wave;
    float bar = pow(blade,1.35)*(1.-smoothstep(.88,1.,blade));
    vec3 col = mix(first,second,smoothstep(-.4,.28,d));
    col += (.1+.31*bar)*glow(d,33.) + .085*(bar-.4)*glow(d,4.);
    col *= .83+.17*smoothstep(0.,.31,p.y);
    outColor = vec4(col,1.)*min(1.,.5-edge);
}