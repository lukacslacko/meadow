import * as T from './vendor/three.module.min.js';
import { SNOW_DEPTH, SOIL_STRIDE } from './model-layout.js?v=18';

const maximumFlakes = 4200;

export class SnowCover extends T.Mesh {
  constructor(terrain) {
    const geometry = terrain.clone();
    const position = geometry.getAttribute('position');
    position.setUsage(T.DynamicDrawUsage);
    geometry.getAttribute('normal').setUsage(T.DynamicDrawUsage);
    geometry.setAttribute('snowDepth',
      new T.BufferAttribute(new Float32Array(position.count), 1).setUsage(T.DynamicDrawUsage));
    const material = new T.MeshStandardMaterial({ color: '#eef5fc', roughness: .88 });
    material.onBeforeCompile = shader => {
      shader.vertexShader = `
        attribute float snowDepth;
        varying float vSnowDepth;
        varying vec2 vSnowPosition;
      ` + shader.vertexShader.replace('#include <begin_vertex>', `
        #include <begin_vertex>
        vSnowDepth = snowDepth;
        vSnowPosition = (modelMatrix * vec4(position, 1.0)).xz;
      `);
      shader.fragmentShader = `
        varying float vSnowDepth;
        varying vec2 vSnowPosition;

        float snowHash(vec2 p) {
          vec3 v = fract(vec3(p.xyx) * .1031);
          v += dot(v, v.yzx + 33.33);
          return fract((v.x + v.y) * v.z);
        }

        float snowNoise(vec2 p) {
          vec2 cell = floor(p);
          vec2 f = fract(p);
          f = f * f * (3.0 - 2.0 * f);
          return mix(mix(snowHash(cell), snowHash(cell + vec2(1, 0)), f.x),
            mix(snowHash(cell + vec2(0, 1)), snowHash(cell + vec2(1, 1)), f.x), f.y);
        }
      ` + shader.fragmentShader.replace('#include <color_fragment>', `
        #include <color_fragment>
        float drift = snowNoise(vSnowPosition * 9.0);
        float grain = snowNoise(vSnowPosition * 71.0);
        float edge = smoothstep(.001 + drift * .013, .019 + drift * .017, vSnowDepth);
        if (edge < .045) discard;
        diffuseColor.rgb *= mix(vec3(.76, .82, .86), vec3(.97 + .045 * grain), edge);
      `);
    };
    super(geometry, material);
    this.floor = position.array.slice();
    this.receiveShadow = true;
    this.frustumCulled = false;
    this.visible = false;
  }

  update(soil, grid, meanDepth) {
    this.visible = meanDepth > 0;
    if (!this.visible) return;
    const position = this.geometry.getAttribute('position');
    const depth = this.geometry.getAttribute('snowDepth');
    const at = (x, z) => soil[(z * grid + x) * SOIL_STRIDE + SNOW_DEPTH];
    const tile = v => T.MathUtils.clamp((.5 + v / 2.4) * grid - .5, 0, grid - 1);
    for (let i = 0; i < position.count; i++) {
      const offset = i * 3;
      const x = tile(this.floor[offset]), z = tile(this.floor[offset + 2]);
      const col = Math.floor(x), row = Math.floor(z);
      const right = Math.min(col + 1, grid - 1), far = Math.min(row + 1, grid - 1);
      const nearDepth = T.MathUtils.lerp(at(col, row), at(right, row), x - col);
      const farDepth = T.MathUtils.lerp(at(col, far), at(right, far), x - col);
      const thickness = T.MathUtils.lerp(nearDepth, farDepth, z - row);
      position.setY(i, this.floor[offset + 1] + .0015 + thickness);
      depth.setX(i, thickness);
    }
    position.needsUpdate = depth.needsUpdate = true;
    this.geometry.computeVertexNormals();
  }
}

export class Snowfall extends T.Points {
  constructor(random) {
    const geometry = new T.BufferGeometry();
    geometry.setAttribute('position',
      new T.BufferAttribute(Float32Array.from({ length: maximumFlakes * 3 }, random), 3));
    const material = new T.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      uniforms: {
        time: { value: 0 },
        width: { value: 1 },
        ceiling: { value: 2 },
        wind: { value: 0 },
        pixels: { value: 1 },
      },
      vertexShader: `
        uniform float time, width, ceiling, wind, pixels;
        varying float vOpacity;
        void main() {
          float phase = position.z * 6.283;
          float drop = fract(position.y + time * (.19 + .13 * position.z));
          float x = fract(position.x + time * (.012 + .052 * wind)) - .5;
          float z = fract(position.z + .012 * sin(time * 1.3 + phase)) - .5;
          vec3 p = vec3(x * width + sin(time * 2.3 + phase) * .085,
            ceiling * (1.0 - drop) - .025, z * width);
          vec4 view = modelViewMatrix * vec4(p, 1.0);
          gl_Position = projectionMatrix * view;
          gl_PointSize = pixels * clamp((4.8 + 4.3 * position.x) / max(-view.z, .2), 1.8, 9.0);
          vOpacity = (.49 + .47 * position.y) * smoothstep(0.0, .07, drop)
            * (1.0 - smoothstep(.89, 1.0, drop));
        }
      `,
      fragmentShader: `
        varying float vOpacity;
        void main() {
          float edge = 1.0 - smoothstep(.20, .48, length(gl_PointCoord - vec2(.5)));
          gl_FragColor = vec4(.94, .98, 1.0, vOpacity * edge);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
    });
    super(geometry, material);
    this.frustumCulled = false;
    this.visible = false;
  }

  update(time, snowfall, wind, scale, walking, pixelRatio) {
    this.geometry.setDrawRange(0, Math.min(maximumFlakes, Math.ceil((15 + 19 * snowfall) * scale ** 2)));
    const uniforms = this.material.uniforms;
    uniforms.time.value = time % 600;
    uniforms.wind.value = wind;
    uniforms.width.value = 3.5 * scale;
    uniforms.ceiling.value = walking ? 3.6 : 2.25;
    uniforms.pixels.value = pixelRatio;
  }
}

// A dusting on exposed, upward facing surfaces. This visual layer follows
// the snowpack and thaw, without counting a second store of meltwater.
export function catchSnow(material, load) {
  const compile = material.onBeforeCompile;
  const key = material.customProgramCacheKey();
  material.onBeforeCompile = (shader, renderer) => {
    compile.call(material, shader, renderer);
    shader.uniforms.surfaceSnow = load;
    shader.vertexShader = 'varying vec3 weatherPosition;\n' + shader.vertexShader.replace(
      '#include <project_vertex>', `#include <project_vertex>
        weatherPosition = (modelMatrix * instanceMatrix * vec4(transformed,1.)).xyz;`);
    shader.fragmentShader = 'varying vec3 weatherPosition; uniform float surfaceSnow;\n' +
      shader.fragmentShader.replace('#include <normal_fragment_maps>', `
        #include <normal_fragment_maps>
        if (surfaceSnow > .01) {
          float top = dot(normal, viewMatrix[1].xyz);
          float irregular = sin(dot(weatherPosition,vec3(-23.,32.,14.))) *
                            cos(dot(weatherPosition,vec3(46.,-15.,-17.)));
          float cover = smoothstep(.98 - .60 * surfaceSnow, 1.14 - .54 * surfaceSnow,
                                   top + .23 * irregular);
          diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.77,.85,.94), cover * min(1., surfaceSnow*2.));
        }`);
  };
  material.customProgramCacheKey = () => key + '-snow';
}
