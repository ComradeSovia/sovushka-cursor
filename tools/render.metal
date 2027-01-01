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
    float4 rows[3 * @JOINT_COUNT@];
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
    int lid=int(v.joints.x)-@LID_ID@;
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
        v.joints.x=@HEAD_ID@;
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

@SURFACE@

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
