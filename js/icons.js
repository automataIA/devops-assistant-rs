import { icons } from 'lucide';

// Convert kebab-case icon name ("arrow-left") to PascalCase key ("ArrowLeft")
function toPascalCase(name) {
  return name.split('-').map(w => w.charAt(0).toUpperCase() + w.slice(1)).join('');
}

function buildSvg(children, size, cls) {
  // Lucide 0.511+ exports icons as array of [tag, attrs] children (no default SVG attrs)
  const attrs = {
    xmlns: 'http://www.w3.org/2000/svg',
    width: size,
    height: size,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': '2',
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round'
  };
  if (cls) attrs['class'] = cls;

  const attrsStr = Object.entries(attrs)
    .map(([k, v]) => `${k}="${v}"`)
    .join(' ');

  const childrenStr = children
    .map(([tag, a]) => {
      const aStr = Object.entries(a).map(([k, v]) => `${k}="${v}"`).join(' ');
      return `<${tag} ${aStr}/>`;
    })
    .join('');

  return `<svg ${attrsStr}>${childrenStr}</svg>`;
}

window.getLucideIcon = function (name, size, cls) {
  const key = toPascalCase(name);
  const icon = icons[key];
  if (!icon) {
    console.warn('[lucide] icon not found:', name);
    return '';
  }
  // icon is now directly the children array
  return buildSvg(icon, size || 16, cls || '');
};
