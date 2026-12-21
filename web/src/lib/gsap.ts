import gsap from 'gsap'

export { gsap }

export function prefersReducedMotion() {
  return (
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  )
}

export function fadeInUp(
  targets: gsap.TweenTarget,
  options: { delay?: number; stagger?: number; y?: number } = {},
) {
  if (prefersReducedMotion()) return
  gsap.fromTo(
    targets,
    { autoAlpha: 0, y: options.y ?? 8 },
    {
      autoAlpha: 1,
      y: 0,
      duration: 0.24,
      ease: 'power2.out',
      delay: options.delay ?? 0,
      stagger: options.stagger ?? 0,
      overwrite: 'auto',
    },
  )
}

export function fadeIn(targets: gsap.TweenTarget, delay = 0) {
  if (prefersReducedMotion()) return
  gsap.fromTo(
    targets,
    { autoAlpha: 0 },
    { autoAlpha: 1, duration: 0.2, ease: 'power1.out', delay, overwrite: 'auto' },
  )
}
