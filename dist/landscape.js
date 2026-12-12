import * as T from './vendor/three.module.min.js';

// A distant, cylindrical view, outside the simulation boundary. The lower field
// is projected onto the ground so it moves underfoot when walking near an edge.
export class Landscape extends T.Mesh {
  constructor() {
    const loader = new T.TextureLoader();
    function panorama(file) {
      const map = loader.load(new URL(file, import.meta.url).href);
      map.colorSpace = T.SRGBColorSpace;
      map.wrapS = T.MirroredRepeatWrapping;
      map.anisotropy = 4;
      return { value: map };
    }
    super(new T.SphereGeometry(1, 48, 28), new T.ShaderMaterial({
      side: T.BackSide, depthWrite: false, toneMapped: false,
      uniforms: {
        summer: panorama('foothills-summer.webp'), winter: panorama('foothills-winter.webp'),
        green: { value: 1 }, cloud: { value: 0 }, snow: { value: 0 },
        halfWidth: { value: 6 }, light: { value: 1 }, sunDir: { value: new T.Vector3() },
      },
      vertexShader: `
        varying vec3 ray;
        void main() {
          ray = position;
          gl_Position = projectionMatrix * vec4(mat3(viewMatrix) * position, 1.);
          gl_Position.z = gl_Position.w * .999999;
        }`,
      fragmentShader: `
        varying vec3 ray;
        uniform sampler2D summer, winter;
        uniform float green, cloud, snow, light, halfWidth;
        uniform vec3 sunDir;
        void main() {
          vec3 d = normalize(ray);
          float elevation = asin(clamp(d.y, -1., 1.));
          vec2 ground = cameraPosition.xz + d.xz * cameraPosition.y / max(.001, -d.y);
          vec2 uv = vec2(.39 + atan(d.x, -d.z) / 3.141593, .411 + elevation * 1.03);
          uv.y = max(.006, uv.y);
          vec3 c = mix(texture2D(winter,uv).rgb, texture2D(summer,uv).rgb, green);
          float field = 1. - smoothstep(.353, .419, uv.y);
          vec2 nearUV = vec2(ground.x * .02 + .5, .16 + .142 * sin(ground.y * .25));
          vec3 closeUp = mix(texture2D(winter,nearUV).rgb, texture2D(summer,nearUV).rgb, green);
          c = mix(c, closeUp*.81, 1. - smoothstep(-.39, -.15, elevation));
          c = mix(c, vec3(.10,.31,.62), smoothstep(.44, .79, elevation));
          float lum = dot(c,vec3(.2126,.7152,.0722));
          c = mix(c, (.33 + .84*lum) * vec3(.85,.92,1.), snow * field);
          float fromEdge = max(abs(ground.x),abs(ground.y)) - halfWidth;
          float nearField = (1. - smoothstep(-.1, 5.5, fromEdge)) * field;
          vec3 summerGrass = c * vec3(.35,.42,.56) + vec3(.017,.033,.02);
          vec3 straw = c * vec3(.63,.53,.42);
          vec3 snowy = vec3(.73,.79,.87) * (1.22 - .15 * cloud + .23 * lum);
          c = mix(c, mix(mix(straw,summerGrass,green),snowy,snow), nearField);
          c = mix(c, vec3(.62,.70,.78) * (.5 + lum * .62), cloud * smoothstep(.41, .62, uv.y));
          c = mix(c, vec3(.52,.63,.72), (.09 + .24*cloud) * (1.-field));
          float facing = max(dot(d,sunDir), 0.);
          c += (1.-cloud) * vec3(1.,.82,.54) * (.23*pow(facing,6.) + .64*pow(facing,60.) + 6.*pow(facing,800.));
          gl_FragColor = vec4(c * light,1.);
          #include <colorspace_fragment>
        }`,
    }));
    this.fog = new T.FogExp2('#d0dce2', .012);
    this.frustumCulled = this.visible = false;
    this.renderOrder = -1;
  }

  update(daylight, temperature, cloudCover, depth, sun) {
    const u = this.material.uniforms;
    u.green.value = T.MathUtils.smoothstep(daylight * .71 + temperature * .29, 7.3, 13.6);
    u.snow.value = T.MathUtils.smoothstep(depth, .004, .039);
    u.cloud.value = cloudCover;
    u.light.value = .76 + daylight * .019 - cloudCover * .33;
    u.sunDir.value.copy(sun).normalize();
    this.fog.density = .010 + .025 * cloudCover + .004 * u.snow.value;
  }
}

// Outside the patch view, keep the original transparent canvas. In Walk,
// resolve linear HDR colour and perspective depth together before display.
export class WalkLens {
  constructor() {
    this.target = new T.WebGLRenderTarget(1, 1, {
      type: T.HalfFloatType, depthTexture: new T.DepthTexture(1, 1), samples: 2,
    });
    this.size = new T.Vector2();
    const shader = new T.ShaderMaterial({
      depthWrite: false, depthTest: false,
      uniforms: {
        frame: { value: this.target.texture }, zBuffer: { value: this.target.depthTexture },
        clip: { value: new T.Vector2() }, pixel: { value: new T.Vector2() },
        focus: { value: 4.2 }, aperture: { value: 4.5 },
      },
      vertexShader: `
        varying vec2 coord;
        void main() {
          coord = uv;
          gl_Position = vec4(position.xy,0.,1.);
        }`,
      fragmentShader: `
        uniform sampler2D frame, zBuffer;
        uniform vec2 pixel, clip;
        uniform float focus, aperture;
        varying vec2 coord;
        float distanceAt(vec2 uv) {
          float z = texture2D(zBuffer, uv).r;
          return clip.x * clip.y / (clip.y - z * (clip.y - clip.x));
        }
        void main() {
          float z = distanceAt(coord);
          float radius = min(9., abs(1./z - 1./focus) * aperture);
          vec3 color = texture2D(frame, coord).rgb;
          float noise = fract(52.982 * fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))));
          if (radius > .48) {
            // Spiral disk samples, rejecting nearer in-focus silhouettes.
            float weight = 1.;
            float angle = noise * 6.283;
            vec2 a = vec2(cos(angle), sin(angle));
            for (int i=0; i<12; i++) {
              float r = radius * sqrt((float(i) + .5) / 12.);
              vec2 uv = coord + a * pixel * r;
              float sampleZ = distanceAt(uv);
              float circle = abs(1./sampleZ - 1./focus) * aperture;
              float w = sampleZ >= z * .98 ? 1. : smoothstep(r * .42, r + .5, circle);
              color += w * texture2D(frame,uv).rgb;
              weight += w;
              a = mat2(-.73737,.67549,-.67549,-.73737) * a;
            }
            color /= weight;
          }
          // Distant hills already have a photographic response curve.
          vec3 distant = color;
          gl_FragColor = vec4(color, 1.);
          #include <tonemapping_fragment>
          gl_FragColor.rgb = mix(gl_FragColor.rgb, distant, smoothstep(.8, .97, z / clip.y));
          gl_FragColor.rgb += vec3(.004,.006,.010) * (1.-smoothstep(.03,.45,color.g));
          #include <colorspace_fragment>
          gl_FragColor.rgb += (noise - .5) * .011;
        }`,
    });
    this.screen = new T.Mesh(new T.PlaneGeometry(2, 2), shader);
    this.screen.frustumCulled = false;
    this.camera = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  }

  render(renderer, scene, camera, low) {
    const size = renderer.getDrawingBufferSize(this.size);
    const ratio = Math.min(1, Math.sqrt(2400000 / (size.x * size.y)));
    const w = Math.round(size.x * ratio), h = Math.round(size.y * ratio);
    this.target.setSize(w, h);
    const u = this.screen.material.uniforms;
    u.clip.value.set(camera.near, camera.far);
    u.pixel.value.set(1 / w, 1 / h);
    u.focus.value = low ? 1.38 : 4.5;
    u.aperture.value = (low ? 6.7 : 4.9) * h / 1000;
    renderer.setRenderTarget(this.target);
    renderer.render(scene, camera);
    renderer.setRenderTarget(null);
    renderer.render(this.screen, this.camera);
  }
}
