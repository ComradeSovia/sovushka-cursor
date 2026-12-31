// Shared by the Metal and WebGL fragments and the offline supersampler.
// Coordinates are in radii about the projected centre, with +Y down.
// The view ray hits a sphere tangent to the same floor as the boots.
float sat1(float x) { return clamp(x, 0.0f, 1.0f); }
float fadeLine(float d, float halfWidth, float aa) {
    return 1.0f - smoothstep(halfWidth-aa, halfWidth+aa, abs(d));
}
vec3 reverseSpin(vec3 n, vec4 q) {
    vec3 u = -q.xyz;
    return n + 2.0f*cross(u, cross(u,n)+q.w*n);
}
// Inverse deformation from a screen-space ray into the glossy drop.
// The off-diagonal stretch encodes the two diagonal resize directions.
// Positive neck makes a soft waist. Negative neck forms the link cleft.
vec2 liquidPlane(vec2 q, vec4 form) {
    float a=form.x, b=form.y;
    float den=(1.0f+form.w)*max(0.52f,1.0f-a*a-b*b);
    vec2 p=vec2((1.0f-a)*q.x-b*q.y,(1.0f+a)*q.y-b*q.x)/den;
    if(form.z>0.0001f) {
        // A change from vertical to horizontal writing must pass through
        // a rounded centre, without snapping the waist through 90 degrees.
        float tilt=smoothstep(-0.15f,0.15f,a);
        float wx=0.23f-0.98f*exp(-6.0f*p.y*p.y);
        float wy=0.23f-0.98f*exp(-6.0f*p.x*p.x);
        p.x/=1.0f+form.z*(1.0f-tilt)*wx;
        p.y/=1.0f+form.z*tilt*wy;
    } else if(form.z< -0.0001f) {
        p.y-=form.z*(sqrt(sqrt(p.x*p.x+0.0016f))-0.552f);
    }
    return vec2(p.x,-p.y);
}
float liquidHeight(vec4 form) {
    return (1.0f+form.w)*length(vec2(1.0f-form.x,form.y))+max(0.0f,-form.z)*0.27f;
}
vec4 marbleSurface(vec2 uv, vec4 spin, float px, float guide, float compress, vec4 form) {
    float sn = 0.57735026919f;
    float cs = 0.81649658093f;
    // The projected contact shadow follows the new lower surface.
    float height=liquidHeight(form);
    float width=(1.0f+form.w)*length(vec2(1.0f+form.x,form.y));
    vec2 g = vec2(uv.x/width, (uv.y-cs*height)/sn);
    vec2 lightTravel = vec2(0.30f, 0.115f);
    vec2 v = g-lightTravel;
    float chord = dot(v,lightTravel);
    float castDist = dot(v,v)-chord*chord/(1.0f+dot(lightTravel,lightTravel));
    float ao = exp(-2.10f*dot(g,g));
    float dark = 0.28f*(1.0f-smoothstep(0.55f,1.52f,castDist))+0.49f*ao+
                 0.13f*exp(-0.74f*dot(v,v));
    vec3 shadowInk = vec3(0.113f,0.071f,0.149f);
    vec3 rgb = shadowInk*dark;
    float alpha = dark;
    if (guide>0.001f) {
        float d = length(vec2(uv.x,(uv.y-cs)/sn))-1.81f;
        float outer = fadeLine(d,0.137f,px)*0.63f*guide;
        float inner = fadeLine(d,0.059f,px)*guide;
        rgb = mix(rgb,vec3(1.0f,0.992f,0.94f),outer);
        alpha = mix(alpha,1.0f,outer);
        rgb = mix(rgb,vec3(0.88f,0.254f,0.185f),inner);
        alpha = mix(alpha,1.0f,inner);
    }
    // Squash lowers the centre by exactly the loss of height.
    float k = compress*0.52f;
    vec2 ray = vec2(uv.x/(1.0f+k),(uv.y-cs*k)/(1.0f-k));
    vec2 p=liquidPlane(ray,form);
    float r2 = dot(p,p);
    float radial = sqrt(r2);
    float aa = px*0.57f;
    float trim = (1.0f - smoothstep(1.04f-aa,1.04f+aa,radial))*0.84f;
    rgb = mix(rgb,vec3(1.0f,0.964f,0.89f),trim);
    alpha = mix(alpha,1.0f,trim);
    if (radial>1.0f+aa) return vec4(rgb.x,rgb.y,rgb.z,alpha);
    float front = sqrt(max(0.0f,1.0f-r2));
    // Use the surface gradient for lighting so liquid bulges carry
    // moving highlights while the painted ribbon keeps its own spin.
    vec3 n = normalize(vec3(p.x,p.y,front));
    if(abs(form.x)+abs(form.y)+abs(form.z)+abs(form.w)>0.001f){
        float e=0.005f;
        vec2 dx=liquidPlane(ray+vec2(e,0.0f),form)-liquidPlane(ray-vec2(e,0.0f),form);
        vec2 dy=liquidPlane(ray+vec2(0.0f,e),form)-liquidPlane(ray-vec2(0.0f,e),form);
        n=normalize(vec3(dot(p,dx),-dot(p,dy),front*2.0f*e));
    }
    vec3 sky = vec3(n.x,cs*n.y+sn*n.z,-sn*n.y+cs*n.z);
    vec3 materialNormal = reverseSpin(sky,spin);
    vec3 key = normalize(vec3(-0.60f,0.78f,0.58f));
    float lit = sat1(dot(n,key)*0.66f+0.45f);
    float lower = sat1(-n.y*0.94f-0.18f);
    vec3 pigment = mix(vec3(0.49f,0.014f,0.079f),vec3(1.0f,0.151f,0.112f),lit);
    pigment += vec3(0.38f,0.125f,0.048f)*(lower*lower);
    // A rotating ribbon of pale gold and a small star in the lacquer make
    // spin legible even when the centre moves directly towards the viewer.
    float seam = dot(materialNormal,vec3(0.4536f,0.8529f,-0.2583f));
    float ribbon = fadeLine(seam,0.051f,px*0.51f);
    vec2 star = vec2(materialNormal.x*0.88f+materialNormal.y*0.475f,materialNormal.y*0.88f-materialNormal.x*0.475f);
    float starX = sqrt(abs(star.x));
    float starY = sqrt(abs(star.y));
    float badge = 1.0f-smoothstep(0.593f-px,0.593f+px,starX+starY);
    vec3 gold = mix(vec3(0.84f,0.26f,0.058f),vec3(1.0f,0.847f,0.421f),lit);
    pigment = mix(pigment,gold,max(0.81f*ribbon,badge));
    float rim = (1.0f-front)*(1.0f-front);
    pigment = mix(pigment,vec3(0.39f,0.032f,0.072f),rim*0.77f);
    float gleam = pow(sat1(dot(n,normalize(vec3(-0.38f,0.49f,0.78f)))),31.0f);
    float glint = pow(sat1(dot(n,normalize(vec3(-0.13f,0.626f,0.765f)))),210.0f);
    float bounce = pow(sat1(dot(n,normalize(vec3(0.38f,-0.82f,0.39f)))),15.0f);
    pigment += vec3(0.26f,0.187f,0.095f)*bounce;
    pigment = mix(pigment,vec3(1.0f,0.986f,0.931f),sat1(1.44f*gleam+glint*0.66f));
    float cover = 1.0f-smoothstep(1.0f-aa,1.0f+aa,radial);
    rgb=mix(rgb,pigment,cover);
    alpha=mix(alpha,1.0f,cover);
    return vec4(rgb.x,rgb.y,rgb.z,alpha);
}

// Camera depth in character-height units. Compare with the last actual
// skinned triangle at this sample. Floor marks are hidden behind either boot.
float marbleDepth(vec2 uv,float radius,float centreY,float compress,vec4 form) {
    float k=compress*0.52f;
    float cs=0.81649658093f;
    float sn=0.57735026919f;
    vec2 p=liquidPlane(vec2(uv.x/(1.0f+k),(uv.y-cs*k)/(1.0f-k)),form);
    float r=dot(p,p);
    if(r>1.11f)return (-0.5f+(centreY+uv.y*radius)*cs)/sn;
    float z=(liquidHeight(form)*radius-0.5f+centreY*cs)/sn;
    return z-radius*k*sn+radius*sqrt(max(0.0f,1.0f-r));
}
