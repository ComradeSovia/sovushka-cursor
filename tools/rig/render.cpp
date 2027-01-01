#include <algorithm>
#include <array>
#include <cmath>
#include <vector>

using namespace std;
struct Vec {
    double x, y, z;
    Vec operator+(Vec p) const { return {x + p.x, y + p.y, z + p.z}; }
    Vec operator-(Vec p) const { return {x - p.x, y - p.y, z - p.z}; }
    Vec operator*(double w) const { return {x * w, y * w, z * w}; }
    Vec unit() const { return *this * (1. / sqrt(max(1.e-16, x * x + y * y + z * z))); }
    Vec rotate(double sy, double cy, double sp, double cp) const {
        double depth = z * cy - x * sy;
        return {x * cy + z * sy, y * cp - depth * sp, depth * cp + y * sp};
    }
};
struct UV {
    double u, v;
};
struct Color {
    unsigned char r, g, b, a;
    Vec rgb() const { return {double(r), double(g), double(b)}; }
};
struct Face {
    int a, b, c;
};

static Vec texture(const Color *tex, int width, double u, double v) {
    double x = clamp(u * width - .5, 0., width - 1.00001);
    double y = clamp(v * width - .5, 0., width - 1.00001);
    int ix = x, iy = y;
    double f = x - ix, g = y - iy;
    tex += ix + iy * width;
    return (tex[0].rgb() * (1 - f) + tex[1].rgb() * f) * (1 - g) +
           (tex[width].rgb() * (1 - f) + tex[width + 1].rgb() * f) * g;
}
static unsigned char byteValue(double x) {
    return clamp(x + .5, 0., 255.);
}


// One source for the three sphere renderers. Only the offline tool uses
// the following thin vector adapter.
using vec2 = float __attribute__((ext_vector_type(2)));
using vec3 = float __attribute__((ext_vector_type(3)));
using vec4 = float __attribute__((ext_vector_type(4)));
#define vec2(...) (vec2{__VA_ARGS__})
#define vec3(...) (vec3{__VA_ARGS__})
#define vec4(...) (vec4{__VA_ARGS__})
static float dot(vec3 a,vec3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
static float dot(vec2 a,vec2 b){return a.x*b.x+a.y*b.y;}
static float length(vec2 a){return sqrt(dot(a,a));}
static vec3 normalize(vec3 a){return a/sqrt(dot(a,a));}
static vec3 cross(vec3 a,vec3 b){return a.yzx*b.zxy-a.zxy*b.yzx;}
template <typename T> static T mix(T a,T b,float t){return a+(b-a)*t;}
static float smoothstep(float a,float b,float t){
    float k=clamp((t-a)/(b-a),0.f,1.f);
    return k*k*(3.f-2.f*k);
}
#include "../../apps/browser/renderer/surface.glsl"

extern "C" void sphere(Color *dst, int width, float radius, const float *spin,
                       float guide, float compress, const float *depth, int n,
                       float x, float y, float unit) {
    const vec4 q=vec4(spin[0],spin[1],spin[2],spin[3]);
    for(int j=0;j<width;++j)for(int i=0;i<width;++i){
        float dx=(i+.5f-.5f*width),dy=(j+.5f-.5f*width);
        vec2 uv=vec2(dx,dy)/radius;
        auto rgba=marbleSurface(uv,q,1.f/radius,guide,compress,vec4(0.f,0.f,0.f,0.f));
        int sx=int((.5f+(x+dx)/(1.5f*unit))*n);
        int sy=int((.5f+(y+dy)/(1.5f*unit))*n);
        if(depth&&sx>=0&&sx<n&&sy>=0&&sy<n){
            float d=marbleDepth(uv,radius/unit,y/unit,compress,vec4(0.f,0.f,0.f,0.f));
            if(depth[sy*n+sx]>d)rgba*=0.f;
        }
        dst[j*width+i]={byteValue(rgba.x*255),byteValue(rgba.y*255),byteValue(rgba.z*255),byteValue(rgba.w*255)};
    }
}

// Cast the entire skinned surface onto the floor along the scene light.
// Weight near-contact triangles more heavily, then approximate a soft source.
static vector<float> cast(const vector<Vec>&p,const Face *tris,int nf,int n){
    vector<float> mask(n*n,0.f);
    for(int i=0;i<nf;i++){
        auto [a,b,c]=tris[i];
        Vec v=p[a],u=p[b]-v,t=p[c]-v;
        double det=u.x*t.y-u.y*t.x;
        if(abs(det)<1e-8)continue;
        int x0=max(0,int(min({v.x,p[b].x,p[c].x}))),x1=min(n-1,int(max({v.x,p[b].x,p[c].x})));
        int y0=max(0,int(min({v.y,p[b].y,p[c].y}))),y1=min(n-1,int(max({v.y,p[b].y,p[c].y})));
        for(int y=y0;y<=y1;++y)for(int x=x0;x<=x1;++x){
            double dx=x+.5-v.x,dy=y+.5-v.y;
            double s=(dx*t.y-dy*t.x)/det,r=(dy*u.x-dx*u.y)/det;
            if(s<0||r<0||s+r>1)continue;
            auto& target=mask[y*n+x];
            target=max(target,float(.154+.48*exp(-max(0.,v.z+u.z*s+t.z*r)*10.)));
        }
    }
    vector<float> tmp(n*n,0.f);
    for(int stride:{1,n}){
        for(int i=2*stride;i<n*n-2*stride;i++)
            tmp[i]=.0625f*(mask[i-2*stride]+4*mask[i-stride]+6*mask[i]+4*mask[i+stride]+mask[i+2*stride]);
        tmp.swap(mask);
    }
    return mask;
}

extern "C" void draw(const Vec *position, const Vec *normal, const UV *uv, const Color *color,
                     const Face *tris, int count, int nf, const Color *tex, int tw, Color *output,
                     int res, int samples, double yaw, double pitch, int shadow, int flags, float *zs) {
    const bool light = (flags & 1) != 0;
    const double perspective = (flags & 2) ? 0. : .105;
    int w = res * samples;
    vector<Vec> p(count), n(count), projection(count);
    int mapSize=clamp(res/2,80,224);
    bool ground=shadow>0 && abs(pitch-.61547970867)<1e-4;
    vector<float> depth(w * w, -10.f);
    vector<Color> buf(w * w);
    double sy = sin(yaw), cy = cos(yaw), sp = sin(pitch), cp = cos(pitch);
    for (int i = 0; i < count; i++) {
        Vec a = (position[i] - Vec{0, 0, .064}).rotate(sy, cy, sp, cp);
        double k = w / (1.5 - perspective * a.z);
        p[i] = {w * .5 + a.x * k, w * .5 - a.y * k, a.z};
        if(ground){
            double height=position[i].y+.5;
            double z=(position[i].z-.064)*cy-position[i].x*sy;
            projection[i]={mapSize*(.5+(a.x+.30*height)/1.5),mapSize*(.5+(.5*cp+(z+.115*height)*sp)/1.5),height};
        }
        n[i] = normal[i].rotate(sy, cy, sp, cp);
    }
    for (int i = 0; i < nf; i++) {
        auto [a, b, c] = tris[i];
        Vec v = p[a], u = p[b] - v, t = p[c] - v;
        double det = u.x * t.y - u.y * t.x;
        if (abs(det) < 1.e-9)
            continue;
        int x0 = max(0, int(min({v.x, p[b].x, p[c].x}))),
            x1 = min(w - 1, int(max({v.x, p[b].x, p[c].x})));
        int y0 = max(0, int(min({v.y, p[b].y, p[c].y}))),
            y1 = min(w - 1, int(max({v.y, p[b].y, p[c].y})));
        for (int y = y0; y <= y1; y++)
            for (int x = x0; x <= x1; x++) {
                double dx = x + .5 - v.x, dy = y + .5 - v.y;
                double s = (dx * t.y - dy * t.x) / det, r = (dy * u.x - dx * u.y) / det, q = 1. - s - r;
                if (q < 0 || s < 0 || r < 0)
                    continue;
                double z = v.z + u.z * s + t.z * r;
                int k = y * w + x;
                if (z < depth[k])
                    continue;
                depth[k] = z;
                Vec rgb = color[a].a ? color[a].rgb() * q + color[b].rgb() * s + color[c].rgb() * r
                                     : texture(tex, tw, uv[a].u * q + uv[b].u * s + uv[c].u * r,
                                               uv[a].v * q + uv[b].v * s + uv[c].v * r);
                Vec l = (n[a] * q + n[b] * s + n[c] * r).unit();
                double d = -.39 * l.x + .66 * l.y + .64 * l.z;
                double lit = light ? .909 + .168 * d : 1.;
                double edge = light ? max(0., 1. - abs(l.z)) : 0;
                double rim = 6. * edge * edge;
                Vec out = rgb * lit + Vec{rim, rim * .87, rim * .72};
                buf[k] = {byteValue(out.x), byteValue(out.y), byteValue(out.z), 255};
            }
    }
    auto mask=ground?cast(projection,tris,nf,mapSize):vector<float>{};
    for (int y = 0; y < res; y++)
        for (int x = 0; x < res; x++) {
            Vec sum{};
            int alpha = 0;
            for (int j = 0; j < samples; j++)
                for (int i = 0; i < samples; i++) {
                    Color b = buf[(y * samples + j) * w + x * samples + i];
                    sum = sum + b.rgb();
                    alpha += b.a;
                }
            double edges = alpha / 255.;
            if(zs)zs[y*res+x]=depth[(y*samples+samples/2)*w+x*samples+samples/2];
            if(ground){
                float u=clamp((x+.5f)/res*mapSize-.5f,0.f,mapSize-1.0001f);
                float v=clamp((y+.5f)/res*mapSize-.5f,0.f,mapSize-1.0001f);
                int ix=int(u),iy=int(v),k=iy*mapSize+ix;
                float a=mix(mask[k],mask[k+1],u-ix);
                float b=mix(mask[k+mapSize],mask[k+mapSize+1],u-ix);
                float alpha=mix(a,b,v-iy);
                double g=(y+.5)/res-.5-cp/3,dx=(x+.5)/res-.5;
                alpha+=.153*exp(-dx*dx*56.-g*g*482.);
                double edge=clamp((.392-max(abs(dx),abs((y+.5)/res-.5)))*19.,0.,1.);
                double s=alpha*(shadow/84.)*(samples*samples-edges)*edge;
                sum=sum+Vec{40,27,51}*s;
                edges+=s;
            }else if (shadow > 0) {
                double floor = .832 - .326 * std::max(0., .985 - cp);
                double h = (double(y) / res - floor) * 24., v = (double(x) / res - .5) * (flags & 4 ? 4.86 : 5.8);
                double s = exp(-(v * v + h * h) * 1.6) * shadow / 255. * (samples * samples - edges);
                sum = sum + Vec{32, 20, 45} * s;
                edges += s;
            }
            if (edges > 0)
                sum = sum * (1 / edges);
            output[res * y + x] = {byteValue(sum.x), byteValue(sum.y), byteValue(sum.z),
                                   byteValue(edges * 255. / (samples * samples))};
        }
}
