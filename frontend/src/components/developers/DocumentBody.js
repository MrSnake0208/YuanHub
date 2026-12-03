import { defineComponent, h } from 'vue'
import { RouterLink } from 'vue-router'
import DocumentCode from './DocumentCode.vue'
import { markdownImageAlt } from '@/utils/markdownDocument.js'
import './documentBody.css'

// Marked only lexes: all output is Vue text or an explicitly selected element.
// Never pass Markdown HTML, attributes or tag names into innerHTML/h().
export default defineComponent({
  props: {
    tokens: { type: Array, required: true },
    resolveLink: { type: Function, required: true },
    resolveImage: Function,
    onOpenImage: Function,
    anchorHeadings: { type: Boolean, default: true },
    qqIssues: Map
  },
  setup(props, { slots }) {
    const text = value => String(value || '').replace(/&(amp|lt|gt|quot|apos|#39);/g, (_, entity) => ({ amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", '#39': "'" })[entity])
    function render(tokens, images, insideLink = false) {
      return tokens.map(token => {
        const issue = props.qqIssues?.get(token)
        if (issue && slots.qqUnsupported) return slots.qqUnsupported({ issue })
        const children = () => token.tokens ? render(token.tokens, images, insideLink) : text(token.text)
        const linkChildren = () => token.tokens ? render(token.tokens, images, true) : text(token.text)
        switch (token.type) {
          case 'space': case 'def': return null
          case 'heading':
            if (token.coverTitle) return h('span', { id: token.id })
            if (!token.id || !props.anchorHeadings) return h(`h${Math.max(2, token.depth)}`, children())
            return h(`h${Math.max(2, token.depth)}`, { id: token.id, tabindex: -1 }, [
              h(RouterLink, { to: '#' + encodeURIComponent(token.id), class: 'document-heading-link', 'aria-label': '跳转到 ' + token.text }, { default: linkChildren })
            ])
          case 'paragraph': return h('p', children())
          case 'text': case 'escape': return children()
          case 'strong': return h('strong', children())
          case 'em': return h('em', children())
          case 'del': return h('del', children())
          case 'codespan': return h('code', token.text)
          case 'br': return h('br')
          case 'hr': return h('hr')
          case 'blockquote': return h('blockquote', children())
          case 'code': return h(DocumentCode, { text: token.text, language: (token.lang || '').split(/\s/)[0] })
          case 'list': return h(token.ordered ? 'ol' : 'ul', token.ordered ? { start: token.start } : {}, token.items.map(item => h('li', render(item.tokens, images, insideLink))))
          case 'checkbox': return h('input', { type: 'checkbox', disabled: true, checked: token.checked, 'aria-label': token.checked ? '已完成' : '未完成' })
          case 'table': return h('div', { class: 'document-table-scroll', tabindex: 0, role: 'region', 'aria-label': '文档表格，可横向滚动' }, [
            h('table', [
              h('thead', [h('tr', token.header.map(cell => h('th', { scope: 'col' }, render(cell.tokens, images, insideLink))))]),
              h('tbody', token.rows.map(row => h('tr', row.map(cell => h('td', render(cell.tokens, images, insideLink))))))
            ])
          ])
          case 'link': {
            const link = props.resolveLink(token.href)
            if (!link) return h('span', children())
            if (link.internal) return h(RouterLink, { to: link.href }, { default: linkChildren })
            return h('a', { href: link.href, ...(link.download ? { download: link.download } : { target: '_blank', rel: 'noopener noreferrer' }) }, linkChildren())
          }
          case 'image': {
            if (!props.resolveImage) return h('span', text(token.text))
            const { alt, width, height } = markdownImageAlt(text(token.text))
            const src = props.resolveImage(token.href)
            if (!src) return h('span', alt)
            const img = h('img', { src, alt, width, height, loading: 'lazy', decoding: 'async', referrerpolicy: 'no-referrer' })
            if (!props.onOpenImage || insideLink) return img
            const index = images.push({ src, alt, caption: alt }) - 1
            return h('button', {
              class: 'help-image-button', type: 'button', 'aria-haspopup': 'dialog', 'aria-label': alt ? '查看大图：' + alt : '查看大图',
              onClick: event => {
                event.currentTarget.focus({ preventScroll: true })
                props.onOpenImage({ images, index })
              }
            }, [img])
          }
          case 'html': return h('span', token.text)
          default: return text(token.raw)
        }
      })
    }
    return () => h('div', { class: 'document-body' }, render(props.tokens, []))
  }
})
