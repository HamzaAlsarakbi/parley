<script lang="ts">
  interface Props {
    size?: number;
    flying?: boolean;
  }
  let { size = 30, flying = false }: Props = $props();
  const uid = Math.random().toString(36).slice(2, 7);
</script>

<svg
  class="parley-logo"
  class:flying
  width={size}
  height={size}
  viewBox="0 0 512 512"
  role="img"
  aria-label="Parley"
>
  <defs>
    <linearGradient id={`bg-${uid}`} x1="0" y1="0" x2="512" y2="512" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#141825" />
      <stop offset="1" stop-color="#07080D" />
    </linearGradient>
    <radialGradient id={`glow-${uid}`} cx="350" cy="256" r="240" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#F59E0B" stop-opacity="0.18" />
      <stop offset="1" stop-color="#F59E0B" stop-opacity="0" />
    </radialGradient>
    <linearGradient id={`gold-body-${uid}`} x1="340" y1="220" x2="432" y2="306" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FDE047" />
      <stop offset="0.52" stop-color="#F59E0B" />
      <stop offset="1" stop-color="#D97706" />
    </linearGradient>
    <linearGradient id={`gold-flap-${uid}`} x1="348" y1="214" x2="424" y2="262" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FEF08A" />
      <stop offset="1" stop-color="#FBBF24" />
    </linearGradient>
  </defs>

  <rect width="512" height="512" rx="118" fill={`url(#bg-${uid})`} />
  <rect class="ambient-glow" width="512" height="512" rx="118" fill={`url(#glow-${uid})`} />

  <g class="dove-rig" transform="translate(8 4)">
    <!-- Far wing anchored tightly behind shoulder -->
    <g class="wing-far">
      <polygon points="292,254 210,100 282,186" fill="#CBD5E1" />
      <polygon points="210,100 198,150 282,186" fill="#94A3B8" />
      <polygon points="198,150 242,248 282,186" fill="#64748B" />
      <polygon points="282,186 242,248 292,254" fill="#475569" />
    </g>

    <!-- Tail -->
    <g class="dove-tail">
      <polygon points="212,312 134,344 126,380 176,384" fill="#E2E8F0" />
      <polygon points="176,384 126,380 152,406 184,394" fill="#F8FAFC" />
      <polygon points="212,312 176,384 222,348" fill="#CBD5E1" />
      <polygon points="176,384 182,412 222,348" fill="#94A3B8" />
    </g>

    <!-- Body and breast -->
    <g class="dove-body">
      <polygon points="212,312 292,254 316,320 222,348" fill="#CBD5E1" />
      <polygon points="292,254 328,220 350,242 316,320" fill="#E2E8F0" />
      <polygon points="212,312 242,248 292,254" fill="#F1F5F9" />
    </g>

    <!-- Near wing anchored tightly along shoulder seam 242,248 -->
    <g class="wing-near">
      <polygon points="242,248 100,136 232,188" fill="#F8FAFC" />
      <polygon points="100,136 130,190 232,188" fill="#E2E8F0" />
      <polygon points="114,188 154,232 232,188" fill="#F1F5F9" />
      <polygon points="138,228 190,270 232,188" fill="#CBD5E1" />
      <polygon points="232,188 190,270 242,248" fill="#F8FAFC" />
      <polygon points="232,188 242,248 292,254" fill="#E2E8F0" />
      <polygon points="212,312 190,270 242,248" fill="#94A3B8" />
    </g>

    <!-- Glowing gold envelope held in beak -->
    <g class="gold-letter">
      <g transform="translate(384 260) rotate(-42)">
        <rect x="-36" y="-24" width="72" height="48" rx="3" fill={`url(#gold-body-${uid})`} />
        <polygon points="-36,24 0,-2 36,24" fill="#D97706" opacity="0.55" />
        <polygon points="-36,-24 0,6 36,-24" fill={`url(#gold-flap-${uid})`} />
        <polyline
          points="-35,-23 0,6 35,-23"
          fill="none"
          stroke="#B45309"
          stroke-width="2.4"
          stroke-linejoin="round"
          opacity="0.6"
        />
      </g>
    </g>

    <!-- Head and beak -->
    <g class="dove-head">
      <polygon points="292,254 292,226 326,204 328,220" fill="#F8FAFC" />
      <polygon points="326,204 354,210 366,232 328,220" fill="#FFFFFF" />
      <polygon points="328,220 366,232 350,242" fill="#E2E8F0" />
      <polygon points="358,224 384,244 358,240" fill="#CBD5E1" />
    </g>
  </g>
</svg>

<style>
  .parley-logo {
    display: block;
    overflow: visible;
    flex: none;
  }

  .dove-rig,
  .wing-near,
  .wing-far,
  .dove-tail,
  .gold-letter,
  .ambient-glow {
    transform-box: view-box;
    transition: transform 0.2s var(--ease), opacity 0.2s var(--ease);
  }

  .dove-rig {
    transform-origin: 268px 256px;
  }
  .wing-near {
    transform-origin: 242px 248px;
  }
  .wing-far {
    transform-origin: 274px 236px;
  }
  .dove-tail {
    transform-origin: 212px 312px;
  }
  .gold-letter {
    transform-origin: 374px 248px;
  }

  :global(.brand:hover) .parley-logo .dove-rig,
  .parley-logo:hover .dove-rig,
  .parley-logo.flying .dove-rig {
    animation: dove-lift 0.34s ease-in-out infinite;
  }

  :global(.brand:hover) .parley-logo .wing-near,
  .parley-logo:hover .wing-near,
  .parley-logo.flying .wing-near {
    animation: wing-near-beat 0.34s cubic-bezier(0.45, 0.05, 0.55, 0.95) infinite;
  }

  :global(.brand:hover) .parley-logo .wing-far,
  .parley-logo:hover .wing-far,
  .parley-logo.flying .wing-far {
    animation: wing-far-beat 0.34s cubic-bezier(0.45, 0.05, 0.55, 0.95) -0.055s infinite;
  }

  :global(.brand:hover) .parley-logo .dove-tail,
  .parley-logo:hover .dove-tail,
  .parley-logo.flying .dove-tail {
    animation: tail-steady 0.34s ease-in-out infinite;
  }

  :global(.brand:hover) .parley-logo .ambient-glow,
  .parley-logo:hover .ambient-glow,
  .parley-logo.flying .ambient-glow {
    opacity: 1.5;
  }

  /* Level, buoyant forward glide: never dips nose-down or looks like falling */
  @keyframes dove-lift {
    0%,
    100% {
      transform: translate(8px, 1px) rotate(-0.8deg);
    }
    45% {
      transform: translate(11px, -8px) rotate(-2deg);
    }
  }

  /* Crisp foreshortened wingbeat locked onto the shoulder seam */
  @keyframes wing-near-beat {
    0%,
    100% {
      transform: scaleY(1) rotate(0deg);
    }
    42% {
      transform: scaleY(0.42) rotate(-9deg);
    }
    76% {
      transform: scaleY(1.05) rotate(4deg);
    }
  }

  @keyframes wing-far-beat {
    0%,
    100% {
      transform: scaleY(1) rotate(0deg);
    }
    42% {
      transform: scaleY(0.48) rotate(8deg);
    }
    76% {
      transform: scaleY(1.04) rotate(-3deg);
    }
  }

  @keyframes tail-steady {
    0%,
    100% {
      transform: rotate(0deg);
    }
    45% {
      transform: rotate(3.5deg);
    }
  }
</style>
