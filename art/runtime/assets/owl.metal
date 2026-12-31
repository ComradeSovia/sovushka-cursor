#include <metal_stdlib>
using namespace metal;

struct Point {
    packed_float3 position;
    char4 normal;
    ushort2 uv;
    uchar4 joints;
    uchar4 weights;
    uchar4 color;
};
struct Uniforms {
    float4 camera;
    float4 state;
    float4 rows[3 * 36];
};
struct Screen {
    float4 position [[position]];
    float3 normal;
    float2 uv;
    float4 color;
    float blush;
};

vertex Screen transform(uint i [[vertex_id]],device const Point* data [[buffer(0)]],
                        constant Uniforms& u [[buffer(1)]], constant int& ground [[buffer(2)]]) {
    Point v=data[i];
    float3 rest=float3(v.position);
    int lid=int(v.joints.x)-30;
    bool hidden=false;
    float blush=0.f;
    if (lid>=6) {
        hidden=(int(u.state.y)&(lid==6?256:512))==0;
        v.joints.x=35;
    } else if (lid>=0) {
        // The GLB uses stepped expression joints. Keep the eyelids flush with
        // the face when cross-fading the body from one action to another.
        hidden=(int(u.state.y)&(1<<lid))==0;
        rest.z+=(lid==2 || lid==4)?.068f:.038f;
        if (lid==2 && (int(u.state.y)&64) && v.color.x<160) {
            float d=(rest.x-.0069f)/.0138f;
            rest.y+=.0068f*(1.f-d*d);
            rest.z+=.0031f*(1.f-d*d);
        }
        v.joints.x=4;
    } else if(v.joints.x==4) {
        float hair=saturate((abs(rest.x)-.108f)*19.f)*saturate((.221f-rest.y)*6.8f)*saturate((rest.y-.018f)*23.f);
        rest.x+=hair*u.state.w;
        rest.z-=hair*abs(u.state.w)*.47f;
    }
    if ((int(u.state.y)&128) && lid<6 && rest.z>.081f) {
        float2 delta=float2(abs(rest.x-.005f)-.082f,rest.y-.129f)/float2(.043f,.025f);
        blush=saturate(1.f-dot(delta,delta));
    }
    float4 x=0,y=0,z=0;
    for(int k=0;k<4;k++){
        if(v.weights[k]==0)break;
        int j=int(v.joints[k])*3;
        float w=float(v.weights[k])*(1.f/255.f);
        x+=w*u.rows[j]; y+=w*u.rows[j+1]; z+=w*u.rows[j+2];
    }
    float4 p=float4(rest,1);
    float3 n=float3(v.normal.xyz)/127.f;
    float3 pos=float3(dot(x,p),dot(y,p),dot(z,p)) - float3(0,0,.064f);
    n=float3(dot(x.xyz,n),dot(y.xyz,n),dot(z.xyz,n));
    float4 a=u.camera;
    pos.xz=pos.xz*a.x+float2(pos.z,-pos.x)*a.y;
    n.xz=n.xz*a.x+float2(n.z,-n.x)*a.y;
    if (ground) {
        float h=max(0.f,pos.y+.5f);
        float2 uv=float2(pos.x+.30f*h,-.5f*a.z-(pos.z+.115f*h)*a.w);
        Screen projected={float4(uv*(2.f/1.5f),hidden?2.f:.5f,1.f),
                          float3(h),float2(0),float4(0),0.f};
        return projected;
    }
    pos.yz=pos.yz*a.z+float2(-pos.z,pos.y)*a.w;
    n.yz=n.yz*a.z+float2(-n.z,n.y)*a.w;
    float zoom=2.f/1.5f;
    Screen o={float4(pos.xy*zoom,hidden?2.f:.5f-pos.z*.53f,1.f),
              n,float2(v.uv)/65535.f,float4(v.color)/255.f,blush};
    return o;
}

fragment float4 paint(Screen v [[stage_in]],texture2d<float> feather [[texture(0)]],
                      constant float4& shade [[buffer(0)]]) {
    constexpr sampler filtering(coord::normalized,address::clamp_to_edge,
                                filter::linear,mip_filter::linear);
    float3 base=mix(feather.sample(filtering,v.uv,bias(-.32f)).rgb,v.color.rgb,v.color.a);
    base=mix(base,float3(1.f,.279f,.26f),.46f*v.blush);
    float3 n=normalize(v.normal);
    float intensity=.909f+.168f*dot(n,float3(-.39f,.66f,.64f));
    float rim=1.f-abs(n.z);
    float3 bounce=float3(.024f,.020f,.017f)+shade.z*float3(.089f,.128f,.178f);
    return float4(base*(intensity+shade.z*.016f)+rim*rim*bounce,1.f);
}

// Flatten the skinned mesh on the floor along the light direction. Max-blend
// density so many overlapping triangles do not create an opaque black patch.
fragment float silhouette(Screen v [[stage_in]]) {
    return .154f+.48f*exp(-10.f*v.normal.x);
}

struct Quad {float4 pos [[position]];float2 uv;};
vertex Quad rectangle(uint i [[vertex_id]]) {
    float2 uv=float2((i<<1)&2,i&2);
    return {float4(uv*float2(2,-2)+float2(-1,1),0.f,1.f),uv};
}

fragment float4 penumbra(Quad v [[stage_in]],texture2d<float> mask [[texture(0)]],
                         constant float4& shade [[buffer(0)]]) {
    constexpr sampler filtering(coord::normalized,address::clamp_to_edge,filter::linear);
    float2 p=v.uv-.5f;
    float edge=saturate((.392f-max(abs(p.x),abs(p.y)))*19.f);
    if(edge<=0.f)return float4(0);
    float g=p.y-shade.x/3.f;
    float density=0.f;
    for(int y=-1;y<=1;++y)for(int x=-1;x<=1;++x){
        float w=(x==0?2.f:1.f)*(y==0?2.f:1.f);
        density+=mask.sample(filtering,v.uv+float2(x,y)*.0106f).x*w;
    }
    float alpha=(density*.0625f+.153f*exp(-p.x*p.x*56.f-g*g*482.f))*edge*shade.y;
    float3 ink=mix(float3(.157f,.106f,.20f),float3(.032f,.014f,.073f),shade.z);
    alpha*=1.f+.25f*shade.z;
    return float4(ink*alpha,alpha);
}

// Shared by the Metal and WebGL fragments and the offline supersampler.
// Coordinates are in radii about the projected centre, with +Y down.
// The view ray hits a sphere tangent to the same floor as the boots.
float sat1(float x) { return clamp(x, 0.0f, 1.0f); }
float fadeLine(float d, float halfWidth, float aa) {
    return 1.0f - smoothstep(halfWidth-aa, halfWidth+aa, abs(d));
}
float3 reverseSpin(float3 n, float4 q) {
    float3 u = -q.xyz;
    return n + 2.0f*cross(u, cross(u,n)+q.w*n);
}
// Inverse deformation from a screen-space ray into the glossy drop.
// The off-diagonal stretch encodes the two diagonal resize directions.
// Positive neck makes a soft waist. Negative neck forms the link cleft.
float2 liquidPlane(float2 q, float4 form) {
    float a=form.x, b=form.y;
    float den=(1.0f+form.w)*max(0.52f,1.0f-a*a-b*b);
    float2 p=float2((1.0f-a)*q.x-b*q.y,(1.0f+a)*q.y-b*q.x)/den;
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
    return float2(p.x,-p.y);
}
float liquidHeight(float4 form) {
    return (1.0f+form.w)*length(float2(1.0f-form.x,form.y))+max(0.0f,-form.z)*0.27f;
}
float4 marbleSurface(float2 uv, float4 spin, float px, float guide, float compress, float4 form) {
    float sn = 0.57735026919f;
    float cs = 0.81649658093f;
    // The projected contact shadow follows the new lower surface.
    float height=liquidHeight(form);
    float width=(1.0f+form.w)*length(float2(1.0f+form.x,form.y));
    float2 g = float2(uv.x/width, (uv.y-cs*height)/sn);
    float2 lightTravel = float2(0.30f, 0.115f);
    float2 v = g-lightTravel;
    float chord = dot(v,lightTravel);
    float castDist = dot(v,v)-chord*chord/(1.0f+dot(lightTravel,lightTravel));
    float ao = exp(-2.10f*dot(g,g));
    float dark = 0.28f*(1.0f-smoothstep(0.55f,1.52f,castDist))+0.49f*ao+
                 0.13f*exp(-0.74f*dot(v,v));
    float3 shadowInk = float3(0.113f,0.071f,0.149f);
    float3 rgb = shadowInk*dark;
    float alpha = dark;
    if (guide>0.001f) {
        float d = length(float2(uv.x,(uv.y-cs)/sn))-1.81f;
        float outer = fadeLine(d,0.137f,px)*0.63f*guide;
        float inner = fadeLine(d,0.059f,px)*guide;
        rgb = mix(rgb,float3(1.0f,0.992f,0.94f),outer);
        alpha = mix(alpha,1.0f,outer);
        rgb = mix(rgb,float3(0.88f,0.254f,0.185f),inner);
        alpha = mix(alpha,1.0f,inner);
    }
    // Squash lowers the centre by exactly the loss of height.
    float k = compress*0.52f;
    float2 ray = float2(uv.x/(1.0f+k),(uv.y-cs*k)/(1.0f-k));
    float2 p=liquidPlane(ray,form);
    float r2 = dot(p,p);
    float radial = sqrt(r2);
    float aa = px*0.57f;
    float trim = (1.0f - smoothstep(1.04f-aa,1.04f+aa,radial))*0.84f;
    rgb = mix(rgb,float3(1.0f,0.964f,0.89f),trim);
    alpha = mix(alpha,1.0f,trim);
    if (radial>1.0f+aa) return float4(rgb.x,rgb.y,rgb.z,alpha);
    float front = sqrt(max(0.0f,1.0f-r2));
    // Use the surface gradient for lighting so liquid bulges carry
    // moving highlights while the painted ribbon keeps its own spin.
    float3 n = normalize(float3(p.x,p.y,front));
    if(abs(form.x)+abs(form.y)+abs(form.z)+abs(form.w)>0.001f){
        float e=0.005f;
        float2 dx=liquidPlane(ray+float2(e,0.0f),form)-liquidPlane(ray-float2(e,0.0f),form);
        float2 dy=liquidPlane(ray+float2(0.0f,e),form)-liquidPlane(ray-float2(0.0f,e),form);
        n=normalize(float3(dot(p,dx),-dot(p,dy),front*2.0f*e));
    }
    float3 sky = float3(n.x,cs*n.y+sn*n.z,-sn*n.y+cs*n.z);
    float3 materialNormal = reverseSpin(sky,spin);
    float3 key = normalize(float3(-0.60f,0.78f,0.58f));
    float lit = sat1(dot(n,key)*0.66f+0.45f);
    float lower = sat1(-n.y*0.94f-0.18f);
    float3 pigment = mix(float3(0.49f,0.014f,0.079f),float3(1.0f,0.151f,0.112f),lit);
    pigment += float3(0.38f,0.125f,0.048f)*(lower*lower);
    // A rotating ribbon of pale gold and a small star in the lacquer make
    // spin legible even when the centre moves directly towards the viewer.
    float seam = dot(materialNormal,float3(0.4536f,0.8529f,-0.2583f));
    float ribbon = fadeLine(seam,0.051f,px*0.51f);
    float2 star = float2(materialNormal.x*0.88f+materialNormal.y*0.475f,materialNormal.y*0.88f-materialNormal.x*0.475f);
    float starX = sqrt(abs(star.x));
    float starY = sqrt(abs(star.y));
    float badge = 1.0f-smoothstep(0.593f-px,0.593f+px,starX+starY);
    float3 gold = mix(float3(0.84f,0.26f,0.058f),float3(1.0f,0.847f,0.421f),lit);
    pigment = mix(pigment,gold,max(0.81f*ribbon,badge));
    float rim = (1.0f-front)*(1.0f-front);
    pigment = mix(pigment,float3(0.39f,0.032f,0.072f),rim*0.77f);
    float gleam = pow(sat1(dot(n,normalize(float3(-0.38f,0.49f,0.78f)))),31.0f);
    float glint = pow(sat1(dot(n,normalize(float3(-0.13f,0.626f,0.765f)))),210.0f);
    float bounce = pow(sat1(dot(n,normalize(float3(0.38f,-0.82f,0.39f)))),15.0f);
    pigment += float3(0.26f,0.187f,0.095f)*bounce;
    pigment = mix(pigment,float3(1.0f,0.986f,0.931f),sat1(1.44f*gleam+glint*0.66f));
    float cover = 1.0f-smoothstep(1.0f-aa,1.0f+aa,radial);
    rgb=mix(rgb,pigment,cover);
    alpha=mix(alpha,1.0f,cover);
    return float4(rgb.x,rgb.y,rgb.z,alpha);
}

// Camera depth in character-height units. Compare with the last actual
// skinned triangle at this sample. Floor marks are hidden behind either boot.
float marbleDepth(float2 uv,float radius,float centreY,float compress,float4 form) {
    float k=compress*0.52f;
    float cs=0.81649658093f;
    float sn=0.57735026919f;
    float2 p=liquidPlane(float2(uv.x/(1.0f+k),(uv.y-cs*k)/(1.0f-k)),form);
    float r=dot(p,p);
    if(r>1.11f)return (-0.5f+(centreY+uv.y*radius)*cs)/sn;
    float z=(liquidHeight(form)*radius-0.5f+centreY*cs)/sn;
    return z-radius*k*sn+radius*sqrt(max(0.0f,1.0f-r));
}


struct Ball {
    float4 spin;
    float4 placement; // centre X,Y in heights relative to actor, radius, window/radius
    float4 state; // inverse pixel radius, floor reticle, squash, test depth
    float4 form; // stretch, shear, waist and inflation
};
fragment float4 lacquer(Quad v [[stage_in]], depth2d<float> depth [[texture(0)]],
                       constant Ball& u [[buffer(0)]]) {
    float2 uv=(v.uv-.5f)*u.placement.w;
    float2 q=.5f+(u.placement.xy+uv*u.placement.z)/1.5f;
    if(u.state.w>0.f && all(q>=0.f) && all(q<1.f)) {
        float d=depth.read(uint2(q*float(depth.get_width())));
        float z=marbleDepth(uv,u.placement.z,u.placement.y,u.state.z,u.form);
        if(d<1.f && d<.5f-.53f*z)return float4(0);
    }
    return marbleSurface(uv,u.spin,u.state.x,u.state.y,u.state.z,u.form);
}
