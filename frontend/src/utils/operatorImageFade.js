import '../styles/operator-image-fade.css'

function onLoad({ currentTarget: image }) {
  if (image.classList.replace('is-pending', 'is-loaded')) {
    image.classList.add('is-fading-in')
  }
}

function onError({ currentTarget: image }) {
  image.classList.remove('is-pending', 'is-fading-in')
}

function setSource(image, source) {
  image.classList.remove('is-pending', 'is-loaded', 'is-fading-in')
  image.classList.toggle('operator-image-fade', Boolean(source))
  if (!source) return
  image.classList.add('is-pending')
}

function settleCompleteImage(image) {
  if (!image.classList.contains('is-pending') || !image.getAttribute('src') || !image.complete) return
  image.classList.remove('is-pending')
  if (image.naturalWidth > 0) image.classList.add('is-loaded')
}

export const operatorImageFade = {
  beforeMount(image, { value }) {
    setSource(image, value)
    image.addEventListener('load', onLoad)
    image.addEventListener('error', onError)
  },
  mounted: settleCompleteImage,
  updated(image, { value, oldValue }) {
    if (value === oldValue) return
    setSource(image, value)
    settleCompleteImage(image)
  },
  beforeUnmount(image) {
    image.removeEventListener('load', onLoad)
    image.removeEventListener('error', onError)
  },
}
