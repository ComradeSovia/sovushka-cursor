// The skinned body and its cast shadow share a 32-byte vertex and one index buffer.
(() => {
  'use strict';
  const data = globalThis.OwlData, rig = globalThis.OwlRig;
  const night = matchMedia('(prefers-color-scheme: dark)');
  const base = document.currentScript?.src
    ? new URL('.', document.currentScript.src).href
    : globalThis.chrome?.runtime?.getURL?.('') ?? '';
  const vertex = `#version 300 es
    precision highp float;
    layout(location=0) in vec3 position;
    layout(location=1) in vec4 normal;
    layout(location=2) in vec2 uv;
    layout(location=3) in uvec4 joints;
    layout(location=4) in vec4 weights;
    layout(location=5) in vec4 color;
    uniform vec4 camera;
    uniform vec4 rows[${3 * data.bones}];
    uniform int expression, projection;
    uniform float hairSway;
    out vec3 n;
    out vec2 tex;
    out vec4 paint;
    out float blush;
    void main() {
      vec3 rest = position;
      uvec4 j = joints;
      int lid = int(j.x) - ${data.lid};
      bool hidden = false;
      blush = 0.;
      if (lid >= 6) {
        hidden = (expression & (lid==6 ? 256 : 512)) == 0;
        j.x = 35u;
      } else if (lid >= 0) {
        hidden = (expression & (1 << lid)) == 0;
        rest.z += (lid == 2 || lid == 4) ? .068 : .038;
        if (lid == 2 && (expression & 64)!=0 && color.r<160./255.) {
          float d=(rest.x-.0069)/.0138;
          rest.yz+=vec2(.0068,.0031)*(1.-d*d);
        }
        j.x = ${data.head}u;
      } else if (j.x == 4u) {
        float hair=clamp((abs(rest.x)-.108)*19.,0.,1.)*
          clamp((.221-rest.y)*6.8,0.,1.)*clamp((rest.y-.018)*23.,0.,1.);
        rest.xz+=hair*vec2(hairSway,-abs(hairSway)*.47);
      }
      if ((expression & 128)!=0 && lid<6 && rest.z>.081) {
        vec2 delta=vec2(abs(rest.x-.005)-.082,rest.y-.129)/vec2(.043,.025);
        blush=clamp(1.-dot(delta,delta),0.,1.);
      }
      vec4 x=vec4(0.), y=x, z=x;
      for (int k=0; k<4; ++k) {
        if (weights[k] == 0.) break;
        int offset = 3 * int(j[k]);
        x += weights[k] * rows[offset];
        y += weights[k] * rows[offset+1];
        z += weights[k] * rows[offset+2];
      }
      vec4 p = vec4(rest, 1.);
      vec3 v = vec3(dot(x,p), dot(y,p), dot(z,p)) - vec3(0.,0.,.064);
      n = vec3(dot(x.xyz, normal.xyz), dot(y.xyz, normal.xyz), dot(z.xyz, normal.xyz));
      v.xz = v.xz * camera.x + vec2(v.z,-v.x) * camera.y;
      n.xz = n.xz * camera.x + vec2(n.z,-n.x) * camera.y;
      if(projection==1){
        float h=max(0.,v.y+.5);
        vec2 ground=vec2(v.x+.30*h,-.5*camera.z-(v.z+.115*h)*camera.w);
        gl_Position=vec4(ground*(2./1.5),hidden?2.:0.,1.);
        n=vec3(h);tex=vec2(0.);paint=vec4(0.);
        return;
      }
      v.yz = v.yz * camera.z + vec2(-v.z,v.y) * camera.w;
      n.yz = n.yz * camera.z + vec2(-n.z,n.y) * camera.w;
      gl_Position = vec4(v.xy * 2. / 1.5, hidden ? 2. : -v.z * 1.06, 1.);
      tex = uv;
      paint = color;
    }`;
  const fragment = `#version 300 es
    precision highp float;
    in vec3 n;
    in vec2 tex;
    in vec4 paint;
    in float blush;
    uniform float dusk;
    uniform sampler2D feather;
    uniform highp int projection;
    out vec4 outColor;
    void main() {
      if(projection==1){outColor=vec4(.154+.48*exp(-10.*n.x));return;}
      vec3 base = mix(texture(feather, tex, -.32).rgb, paint.rgb, paint.a);
      base = mix(base,vec3(1.,.279,.26),.46*blush);
      vec3 norm = normalize(n);
      float intensity = .909 + .168 * dot(norm, vec3(-.39,.66,.64));
      float rim = 1. - abs(norm.z);
      vec3 bounce=vec3(.024,.020,.017)+dusk*vec3(.089,.128,.178);
      outColor = vec4(base * (intensity+.016*dusk) + rim * rim * bounce, 1.);
    }`;

  const plane = `#version 300 es
    precision highp float;
    out vec2 pixel;
    void main(){
      pixel=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
      gl_Position=vec4(pixel*2.-1.,0.,1.);
    }`;
  const shade = `#version 300 es
    precision highp float;
    in vec2 pixel;
    uniform sampler2D mask;
    uniform vec3 direction;
    out vec4 outColor;
    void main(){
      vec2 p = vec2(pixel.x-.5,.5-pixel.y);
      float edge=clamp((.392-max(abs(p.x),abs(p.y)))*19.,0.,1.);
      if(edge<=0.){outColor=vec4(0.);return;}
      float g=p.y-direction.x/3.,density=0.;
      for(int y=-1;y<=1;++y)for(int x=-1;x<=1;++x){
        float w=(x==0?2.:1.)*(y==0?2.:1.);
        density+=texture(mask,pixel+vec2(x,y)*.0106).x*w;
      }
      float alpha=(density*.0625+.153*exp(-p.x*p.x*56.-g*g*482.))*edge*direction.y;
      alpha*=1.+.25*direction.z;
      outColor=vec4(mix(vec3(.157,.106,.20),vec3(.032,.014,.073),direction.z)*alpha,alpha);
    }`;

  // Copy only the small ball to its own movable surface. The two viewports
  // share one WebGL context, a depth texture and a world-space light.
  const sphere = `#version 300 es
    precision highp float;
    precision highp sampler2D;
    in vec2 pixel;
    uniform sampler2D silhouette;
    uniform vec4 spin, placement, state, form;
    out vec4 outColor;
    ${data.surface}
    void main(){
      vec2 uv=vec2(pixel.x-.5,.5-pixel.y)*placement.w;
      vec2 q=.5+(placement.xy+uv*placement.z)*vec2(1.,-1.)/1.5;
      if(state.w>0. && all(greaterThanEqual(q,vec2(0.))) && all(lessThan(q,vec2(1.)))){
        float d=texture(silhouette,q).x;
        float z=marbleDepth(uv,placement.z,placement.y,state.z,form);
        if(d<1. && d<.5-.53*z){outColor=vec4(0.);return;}
      }
      outColor=marbleSurface(uv,spin,state.x,state.y,state.z,form);
    }`;

  function program(gl, vertexCode, fragmentCode) {
    const p=gl.createProgram();
    const attach=(type,src)=>{
      const sh=gl.createShader(type);
      gl.shaderSource(sh,src);
      gl.compileShader(sh);
      if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(sh));
      gl.attachShader(p,sh);
      gl.deleteShader(sh);
    };
    attach(gl.VERTEX_SHADER,vertexCode);
    attach(gl.FRAGMENT_SHADER,fragmentCode);
    gl.linkProgram(p);
    if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p));
    return p;
  }
  class GPU {
    constructor(gl,effects) {
      this.gl=gl;
      this.effects=effects;
      this.player=rig.Player?new rig.Player():null;
      this.idleSpin=new Float32Array([0,0,0,1]);
      const p=this.program=program(gl,vertex,fragment);
      this.projection=gl.getUniformLocation(p,'projection');
      this.cast=program(gl,plane,shade);
      this.direction=gl.getUniformLocation(this.cast,'direction');
      this.sphere=program(gl,plane,sphere);
      this.spin=gl.getUniformLocation(this.sphere,'spin');
      this.placement=gl.getUniformLocation(this.sphere,'placement');
      this.state=gl.getUniformLocation(this.sphere,'state');
      this.liquid=gl.getUniformLocation(this.sphere,'form');
      this.neutral=new Float32Array(4);
      this.scene=gl.createFramebuffer();this.floor=gl.createFramebuffer();
      this.mask=gl.createTexture();this.depth=gl.createTexture();this.color=gl.createTexture();
      this.width=0;
      gl.useProgram(p);
      this.camera = gl.getUniformLocation(p, 'camera');
      this.rows = gl.getUniformLocation(p, 'rows[0]');
      this.expression = gl.getUniformLocation(p, 'expression');
      this.sway = gl.getUniformLocation(p,'hairSway');
      this.dusk = gl.getUniformLocation(p,'dusk');
      const raw = rig.bytes(data.mesh);
      if (raw.length !== data.vertices * 32 + data.indices * 2) throw Error('Incompatible skin');
      this.vbo = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
      const baseSize=data.vertices*32;
      this.props=data.props?.length/32 || 0;
      gl.bufferData(gl.ARRAY_BUFFER,baseSize+this.props*32,gl.STATIC_DRAW);
      gl.bufferSubData(gl.ARRAY_BUFFER,0,raw.subarray(0,baseSize));
      if(this.props)gl.bufferSubData(gl.ARRAY_BUFFER,baseSize,data.props);
      this.ibo = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ibo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, raw.subarray(data.vertices * 32), gl.STATIC_DRAW);
      const attr = (location, count, type, offset, normalized = true) => {
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, count, type, normalized, 32, offset);
      };
      attr(0, 3, gl.FLOAT, 0, false);
      attr(1, 4, gl.BYTE, 12);
      attr(2, 2, gl.UNSIGNED_SHORT, 16);
      gl.enableVertexAttribArray(3);
      gl.vertexAttribIPointer(3, 4, gl.UNSIGNED_BYTE, 32, 20);
      attr(4, 4, gl.UNSIGNED_BYTE, 24);
      attr(5, 4, gl.UNSIGNED_BYTE, 28);
      gl.enable(gl.DEPTH_TEST);
      gl.clearColor(0, 0, 0, 0);
      this.texture = gl.createTexture();
    }
    async upload() {
      const gl = this.gl;
      // Block the local preview's load event until the texture is available.
      // In an extension use a bitmap to avoid a document-level image URL.
      const map = location.protocol === 'file:' && typeof data.albedo==='string' ? await new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = reject;
        image.src = 'data:image/jpeg;base64,' + data.albedo;
      }) : await createImageBitmap(new Blob([rig.bytes(data.albedo)], {type:'image/jpeg'}));
      if (!this.dead) {
        gl.bindTexture(gl.TEXTURE_2D, this.texture);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, map);
        gl.generateMipmap(gl.TEXTURE_2D);
      }
      map.close?.();
      if (gl.getError() !== gl.NO_ERROR && !this.dead) throw Error('Texture upload failed');
    }
    resize(n){
      if(this.width===n)return;
      const gl=this.gl;
      this.width=n;
      this.maskSize=Math.min(160,Math.max(72,Math.ceil(n/3)));
      const attach=(tex,edge,internal,format,type,filter,attachment)=>{
        gl.bindTexture(gl.TEXTURE_2D,tex);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,filter);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,filter);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
        gl.texImage2D(gl.TEXTURE_2D,0,internal,edge,edge,0,format,type,null);
        gl.framebufferTexture2D(gl.FRAMEBUFFER,attachment,gl.TEXTURE_2D,tex,0);
      };
      const validate=()=>{
        if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)
          throw Error('Incomplete stage');
      };
      gl.bindFramebuffer(gl.FRAMEBUFFER,this.floor);
      attach(this.mask,this.maskSize,gl.R8,gl.RED,gl.UNSIGNED_BYTE,gl.LINEAR,gl.COLOR_ATTACHMENT0);
      validate();
      gl.bindFramebuffer(gl.FRAMEBUFFER,this.scene);
      attach(this.depth,n,gl.DEPTH_COMPONENT24,gl.DEPTH_COMPONENT,gl.UNSIGNED_INT,gl.NEAREST,gl.DEPTH_ATTACHMENT);
      attach(this.color,n,gl.RGBA8,gl.RGBA,gl.UNSIGNED_BYTE,gl.NEAREST,gl.COLOR_ATTACHMENT0);
      validate();
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    }
    marble(s){
      const gl=this.gl,fx=this.effects,unit=fx.pixels,r=fx.diameter*.5,n=Math.min(this.width,fx.orb.width);
      const x=(s.hotX??s.tx)+(s.ballX||0)/unit,y=(s.hotY??s.ty)+(s.ballY||0)/unit;
      const guide=s.fx!==false && s.hotX===s.tx && s.hotY===s.ty ? s.guide||0 : 0;
      gl.viewport(0,0,n,n);
      gl.useProgram(this.sphere);
      gl.bindTexture(gl.TEXTURE_2D,this.depth);
      gl.uniform4fv(this.spin,s.spin||this.idleSpin);
      gl.uniform4fv(this.liquid,s.form||this.neutral);
      gl.uniform4f(this.placement,x,y,r/unit,5.4);
      const contact=rig.strike(s.clip)||s.clip==='Tug'||s.clip==='Hold'||s.cuddle||s.act==='Stalk';
      const mask=!(s.hidden&1)&&!(s.opacity<.42)&&
        (!s.livePointer||(contact&&s.hotX===s.tx&&s.hotY===s.ty));
      gl.uniform4f(this.state,5.4/n,guide,s.squash||0,mask?1:0);
      gl.drawArrays(gl.TRIANGLES,0,3);
      fx.orbCtx.globalCompositeOperation='copy';
      fx.orbCtx.drawImage(gl.canvas,0,this.width-n,n,n,0,0,fx.orb.width,fx.orb.height);
      fx.painted(s,mask&&s.livePointer);
    }
    draw(s, t, yaw, elevation, snap) {
      const gl=this.gl,player=s.rig||this.player,n=gl.canvas.width;
      this.resize(n);
      const pose=s.rig ? s.rig.solve() : player.sample(s,t,yaw,elevation,snap);
      const count=pose[1]?data.indices:data.bodyIndices;
      const prop=(pose[1]&768)!==0;
      const light=Number(s.dark ?? night.matches);
      gl.bindFramebuffer(gl.FRAMEBUFFER,this.floor);
      gl.viewport(0,0,this.maskSize,this.maskSize);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.disable(gl.DEPTH_TEST);
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.MAX);
      gl.useProgram(this.program);
      gl.uniform4fv(this.camera,player.camera);
      gl.uniform1i(this.expression,pose[1]);
      gl.uniform1f(this.sway,s.rig?pose[3]:0);
      gl.uniform1f(this.dusk,light);
      gl.uniform4fv(this.rows,player.rows);
      gl.uniform1i(this.projection,1);
      gl.bindTexture(gl.TEXTURE_2D,this.texture);
      gl.drawElements(gl.TRIANGLES,count,gl.UNSIGNED_SHORT,0);
      if(prop)gl.drawArrays(gl.TRIANGLES,data.vertices,this.props);
      gl.disable(gl.BLEND);
      gl.bindFramebuffer(gl.FRAMEBUFFER,this.scene);
      gl.viewport(0,0,n,n);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.useProgram(this.cast);
      gl.uniform3f(this.direction,player.camera[2],Math.max(.14,.917-Math.max(0,pose[0])*3.34),light);
      gl.bindTexture(gl.TEXTURE_2D,this.mask);
      gl.drawArrays(gl.TRIANGLES,0,3);
      gl.enable(gl.DEPTH_TEST);
      gl.useProgram(this.program);
      gl.uniform1i(this.projection,0);
      gl.bindTexture(gl.TEXTURE_2D,this.texture);
      gl.drawElements(gl.TRIANGLES,count,gl.UNSIGNED_SHORT,0);
      if(prop)gl.drawArrays(gl.TRIANGLES,data.vertices,this.props);
      gl.disable(gl.DEPTH_TEST);
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);
      if(s.dot&&this.effects.orbCtx)this.marble(s);
      // The visible canvas never needs a CPU readback or a full-screen buffer.
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER,this.scene);
      gl.blitFramebuffer(0,0,n,n,0,0,n,n,gl.COLOR_BUFFER_BIT,gl.NEAREST);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
      gl.viewport(0,0,n,n);
    }
    destroy() {
      this.dead=true;
      const gl=this.gl;
      for(const tex of [this.texture,this.mask,this.color,this.depth])gl.deleteTexture(tex);
      gl.deleteFramebuffer(this.scene);
      gl.deleteFramebuffer(this.floor);
      gl.deleteBuffer(this.vbo);
      gl.deleteBuffer(this.ibo);
      for(const p of [this.program,this.cast,this.sphere])gl.deleteProgram(p);
    }
  }

  class Viewport {
    constructor(host, fallback = false) {
      this.host = host;
      this.mode = 'Loading';
      this.last = {};
      this.pixels = 96;
      this.previous = this.loaded = -1;
      this.effects = new OwlSparks(host);
      this.ready = Promise.all([this.init(fallback),this.effects.ready]).then(()=>this.mode);
    }
    async init(fallback) {
      if (!fallback) {
        try {
          const canvas = this.canvas = document.createElement('canvas');
          canvas.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;pointer-events:none';
          const gl = canvas.getContext('webgl2', {alpha:true, depth:false, antialias:false, powerPreference:'low-power'});
          if (gl) {
            const gpu = this.gpu = new GPU(gl,this.effects);
            canvas.addEventListener('webglcontextlost', () => this.fallback(), {once:true});
            this.host.append(canvas);
            this.effects.lit(true);
            this.size(this.pixels,this.diameter);
            await gpu.upload();
            if (this.destroyed || !this.gpu) return;
            this.mode = 'WebGL2';
            this.replay();
            return this.mode;
          }
        } catch (error) {
          this.failure=String(error.message||error);
          if (!this.destroyed) console.warn('Sovushka is switching to the atlas.', error);
        }
      }
      this.fallback();
      return this.mode;
    }
    fallback() {
      if (this.destroyed) return;
      this.gpu?.destroy(); this.gpu = null;
      this.canvas?.remove(); this.effects.lit(false);
      this.mode = 'Atlas';
      if (!this.atlas) {
        this.atlas=document.createElement('div');
        this.atlas.style.cssText='position:absolute;pointer-events:none;background-size:1200% 1500%;background-repeat:no-repeat';
        this.host.append(this.atlas);
        this.hideBody(!!this.bodyHidden);
      }
      this.size(this.pixels,this.diameter);
      this.replay();
    }
    replay() {
      if (this.last.clip) this.draw(this.last, this.time, this.yaw, this.elevation, true);
    }
    hideBody(on) {
      this.bodyHidden=on;
      const visibility=on?'hidden':'visible';
      if(this.canvas)this.canvas.style.visibility=visibility;
      if(this.atlas)this.atlas.style.visibility=visibility;
    }
    size(pixels,diameter=OwlRig.diameter(pixels)) {
      this.diameter=diameter;
      if(this.pixels!==pixels)this.gpu?.player?.solver.reset();
      this.pixels = pixels;
      this.effects.size(pixels,diameter);
      this.host.style.width = this.host.style.height = (pixels * 1.5) + 'px';
      if (this.gpu) {
        const n = Math.min(1536, Math.ceil(pixels * 1.5 * Math.min(3, Math.max(2, devicePixelRatio * 1.5))));
        if (this.canvas.width !== n) {
          this.canvas.width = this.canvas.height = n;
          this.gpu.gl.viewport(0, 0, n, n);
        }
      } else if (this.mode === 'Atlas') {
        const n = [32,48,64,96,128,192,256,320].find(v => v >= pixels * devicePixelRatio) || 320;
        if (n !== this.loaded) {
          this.baseSheet = globalThis.OwlAtlas || (base + 'assets/' + n + '.png');
          // The standalone document embeds the 192 px tier at every scale.
          const tier=globalThis.OwlAtlas?192:n;
          const dx=tier===32?3:tier===64?8:Math.round(tier*.15)-1;
          const dy=tier===32?2:Math.round(tier*.112)-1;
          this.baseInset=(dy*100/(tier*1.5))+'% '+(dx*100/(tier*1.5))+'%';
          this.loaded = n;
          this.previous=-1;
          this.acting=undefined;
          this.selectSheet(false);
        }
      }
    }
    selectSheet(acting) {
      if(this.acting===acting)return;
      this.acting=acting;
      this.atlas.style.inset=acting?'0':this.baseInset;
      this.atlas.style.backgroundSize=acting?'1200% 1200%':'1200% 1500%';
      const src=acting?(globalThis.OwlActing||base+'assets/acting.png'):this.baseSheet;
      this.atlas.style.backgroundImage='url("'+src+'")';
    }
    position(s){
      this.effects.position(s);
      const body=this.gpu?this.canvas:this.atlas;
      if(body)body.style.opacity=s.opacity??1;
    }
    draw(s, t, yaw, elevation, snap = false) {
      if (this.destroyed) return;
      if (s !== this.last) {
        if (this.last.rig !== s.rig) this.last={};
        Object.assign(this.last,s);
      }
      this.time = t; this.yaw = yaw; this.elevation = elevation;
      this.position(s);
      this.effects.draw(this.last,false,true);
      if (this.mode === 'WebGL2') {
        this.gpu.draw(s,t,yaw,elevation,snap);
      } else if (this.mode === 'Atlas') {
        const id = s.rig?s.cell:rig.atlas(s, yaw);
        if (id !== this.previous) {
          this.selectSheet(id>=180);
          const local=id>=180?id-180:id;
          this.atlas.style.backgroundPosition = (local % 12 * 100 / 11) + '% ' + (Math.floor(local / 12) * 100 / (id>=180?11:14)) + '%';
          this.previous = id;
        }
      }
    }
    reset() { this.gpu?.player?.reset(); }
    destroy() {
      this.destroyed = true;
      this.last = {};
      this.effects.destroy();
      this.canvas?.remove();
      this.gpu?.destroy();
      this.gpu?.gl.getExtension('WEBGL_lose_context')?.loseContext();
      this.atlas?.remove();
    }
  }
  globalThis.OwlViewport = (host, fallback) => new Viewport(host, fallback);
})();
