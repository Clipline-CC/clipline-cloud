var jn=Object.defineProperty;var Wn=(e,t)=>()=>(e&&(t=e(e=0)),t);var Yn=(e,t)=>{for(var a in t)jn(e,a,{get:t[a],enumerable:!0})};var Na={};Yn(Na,{ApiError:()=>Me,api:()=>C,apiWriteCount:()=>ft,getCsrfToken:()=>qt,setCsrfToken:()=>Se});function Se(e){mt=e}function qt(){return mt}function or(e){try{let t=globalThis.location?.href||"http://clipline.invalid/";return new URL(e,t).origin===new URL(t).origin}catch{return!1}}async function ir(e,t){let a=await e.text();if(!t.includes("application/json"))return a;if(!a.trim())return null;try{return JSON.parse(a)}catch(n){if(e.ok)throw n;return null}}function ft(){return Aa}async function C(e,t={}){let a=(t.method||"GET").toUpperCase();["GET","HEAD","OPTIONS"].includes(a)||(Aa+=1);let n=new Headers(t.headers||{});n.set("Accept","application/json");let r=t.body;r&&typeof r!="string"&&(n.set("Content-Type","application/json"),r=JSON.stringify(r)),or(e)?!["GET","HEAD","OPTIONS"].includes(a)&&mt&&n.set("X-CSRF-Token",mt):n.delete("X-CSRF-Token");let i=await fetch(e,{...t,body:r,credentials:"same-origin",headers:n,method:a}),c=i.headers.get("content-type")||"",p=await ir(i,c);if(!i.ok){i.status===401&&window.dispatchEvent(new CustomEvent("clipline:unauthorized"));let u=typeof p=="object"&&p?.error?p.error:i.statusText;throw new Me(u||"Request failed",i.status)}return p}var mt,Me,Aa,me=Wn(()=>{mt=null;Me=class extends Error{constructor(t,a){super(t),this.status=a}};Aa=0});var lt,O,la,Zn,Ae,ra,ca,ua,Et,at,Ke,da,It,Dt,Ut,Jn,st={},ot=[],Qn=/acit|ex(?:s|g|n|p|$)|rph|grid|ows|mnc|ntw|ine[ch]|zoo|^ord|itera/i,ct=Array.isArray;function Te(e,t){for(var a in t)e[a]=t[a];return e}function Lt(e){e&&e.parentNode&&e.parentNode.removeChild(e)}function At(e,t,a){var n,r,s,i={};for(s in t)s=="key"?n=t[s]:s=="ref"?r=t[s]:i[s]=t[s];if(arguments.length>2&&(i.children=arguments.length>3?lt.call(arguments,2):a),typeof e=="function"&&e.defaultProps!=null)for(s in e.defaultProps)i[s]===void 0&&(i[s]=e.defaultProps[s]);return nt(e,i,n,r,null)}function nt(e,t,a,n,r){var s={type:e,props:t,key:a,ref:n,__k:null,__:null,__b:0,__e:null,__c:null,constructor:void 0,__v:r??++la,__i:-1,__u:0};return r==null&&O.vnode!=null&&O.vnode(s),s}function ut(e){return e.children}function rt(e,t){this.props=e,this.context=t}function qe(e,t){if(t==null)return e.__?qe(e.__,e.__i+1):null;for(var a;t<e.__k.length;t++)if((a=e.__k[t])!=null&&a.__e!=null)return a.__e;return typeof e.type=="function"?qe(e):null}function Xn(e){if(e.__P&&e.__d){var t=e.__v,a=t.__e,n=[],r=[],s=Te({},t);s.__v=t.__v+1,O.vnode&&O.vnode(s),Nt(e.__P,s,t,e.__n,e.__P.namespaceURI,32&t.__u?[a]:null,n,a??qe(t),!!(32&t.__u),r),s.__v=t.__v,s.__.__k[s.__i]=s,ha(n,s,r),t.__e=t.__=null,s.__e!=a&&pa(s)}}function pa(e){if((e=e.__)!=null&&e.__c!=null)return e.__e=e.__c.base=null,e.__k.some(function(t){if(t!=null&&t.__e!=null)return e.__e=e.__c.base=t.__e}),pa(e)}function sa(e){(!e.__d&&(e.__d=!0)&&Ae.push(e)&&!it.__r++||ra!=O.debounceRendering)&&((ra=O.debounceRendering)||ca)(it)}function it(){try{for(var e,t=1;Ae.length;)Ae.length>t&&Ae.sort(ua),e=Ae.shift(),t=Ae.length,Xn(e)}finally{Ae.length=it.__r=0}}function ma(e,t,a,n,r,s,i,c,p,u,d){var _,l,m,f,$,v,T,x=n&&n.__k||ot,L=t.length;for(p=er(a,t,x,p,L),_=0;_<L;_++)(m=a.__k[_])!=null&&(l=m.__i!=-1&&x[m.__i]||st,m.__i=_,v=Nt(e,m,l,r,s,i,c,p,u,d),f=m.__e,m.ref&&l.ref!=m.ref&&(l.ref&&Bt(l.ref,null,m),d.push(m.ref,m.__c||f,m)),$==null&&f!=null&&($=f),(T=!!(4&m.__u))||l.__k===m.__k?(p=fa(m,p,e,T),T&&l.__e&&(l.__e=null)):typeof m.type=="function"&&v!==void 0?p=v:f&&(p=f.nextSibling),m.__u&=-7);return a.__e=$,p}function er(e,t,a,n,r){var s,i,c,p,u,d=a.length,_=d,l=0;for(e.__k=new Array(r),s=0;s<r;s++)(i=t[s])!=null&&typeof i!="boolean"&&typeof i!="function"?(typeof i=="string"||typeof i=="number"||typeof i=="bigint"||i.constructor==String?i=e.__k[s]=nt(null,i,null,null,null):ct(i)?i=e.__k[s]=nt(ut,{children:i},null,null,null):i.constructor===void 0&&i.__b>0?i=e.__k[s]=nt(i.type,i.props,i.key,i.ref?i.ref:null,i.__v):e.__k[s]=i,p=s+l,i.__=e,i.__b=e.__b+1,c=null,(u=i.__i=tr(i,a,p,_))!=-1&&(_--,(c=a[u])&&(c.__u|=2)),c==null||c.__v==null?(u==-1&&(r>d?l--:r<d&&l++),typeof i.type!="function"&&(i.__u|=4)):u!=p&&(u==p-1?l--:u==p+1?l++:(u>p?l--:l++,i.__u|=4))):e.__k[s]=null;if(_)for(s=0;s<d;s++)(c=a[s])!=null&&(2&c.__u)==0&&(c.__e==n&&(n=qe(c)),ga(c,c));return n}function fa(e,t,a,n){var r,s;if(typeof e.type=="function"){for(r=e.__k,s=0;r&&s<r.length;s++)r[s]&&(r[s].__=e,t=fa(r[s],t,a,n));return t}e.__e!=t&&(n&&(t&&e.type&&!t.parentNode&&(t=qe(e)),a.insertBefore(e.__e,t||null)),t=e.__e);do t=t&&t.nextSibling;while(t!=null&&t.nodeType==8);return t}function tr(e,t,a,n){var r,s,i,c=e.key,p=e.type,u=t[a],d=u!=null&&(2&u.__u)==0;if(u===null&&c==null||d&&c==u.key&&p==u.type)return a;if(n>(d?1:0)){for(r=a-1,s=a+1;r>=0||s<t.length;)if((u=t[i=r>=0?r--:s++])!=null&&(2&u.__u)==0&&c==u.key&&p==u.type)return i}return-1}function oa(e,t,a){t[0]=="-"?e.setProperty(t,a??""):e[t]=a==null?"":typeof a!="number"||Qn.test(t)?a:a+"px"}function tt(e,t,a,n,r){var s,i;e:if(t=="style")if(typeof a=="string")e.style.cssText=a;else{if(typeof n=="string"&&(e.style.cssText=n=""),n)for(t in n)a&&t in a||oa(e.style,t,"");if(a)for(t in a)n&&a[t]==n[t]||oa(e.style,t,a[t])}else if(t[0]=="o"&&t[1]=="n")s=t!=(t=t.replace(da,"$1")),i=t.toLowerCase(),t=i in e||t=="onFocusOut"||t=="onFocusIn"?i.slice(2):t.slice(2),e.l||(e.l={}),e.l[t+s]=a,a?n?a[Ke]=n[Ke]:(a[Ke]=It,e.addEventListener(t,s?Ut:Dt,s)):e.removeEventListener(t,s?Ut:Dt,s);else{if(r=="http://www.w3.org/2000/svg")t=t.replace(/xlink(H|:h)/,"h").replace(/sName$/,"s");else if(t!="width"&&t!="height"&&t!="href"&&t!="list"&&t!="form"&&t!="tabIndex"&&t!="download"&&t!="rowSpan"&&t!="colSpan"&&t!="role"&&t!="popover"&&t in e)try{e[t]=a??"";break e}catch{}typeof a=="function"||(a==null||a===!1&&t[4]!="-"?e.removeAttribute(t):e.setAttribute(t,t=="popover"&&a==1?"":a))}}function ia(e){return function(t){if(this.l){var a=this.l[t.type+e];if(t[at]==null)t[at]=It++;else if(t[at]<a[Ke])return;return a(O.event?O.event(t):t)}}}function Nt(e,t,a,n,r,s,i,c,p,u){var d,_,l,m,f,$,v,T,x,L,W,D,U,Q,ne,X,I=t.type;if(t.constructor!==void 0)return null;128&a.__u&&(p=!!(32&a.__u),s=[c=t.__e=a.__e]),(d=O.__b)&&d(t);e:if(typeof I=="function"){_=i.length;try{if(x=t.props,L=I.prototype&&I.prototype.render,W=(d=I.contextType)&&n[d.__c],D=d?W?W.props.value:d.__:n,a.__c?T=(l=t.__c=a.__c).__=l.__E:(L?t.__c=l=new I(x,D):(t.__c=l=new rt(x,D),l.constructor=I,l.render=nr),W&&W.sub(l),l.state||(l.state={}),l.__n=n,m=l.__d=!0,l.__h=[],l._sb=[]),L&&l.__s==null&&(l.__s=l.state),L&&I.getDerivedStateFromProps!=null&&(l.__s==l.state&&(l.__s=Te({},l.__s)),Te(l.__s,I.getDerivedStateFromProps(x,l.__s))),f=l.props,$=l.state,l.__v=t,m)L&&I.getDerivedStateFromProps==null&&l.componentWillMount!=null&&l.componentWillMount(),L&&l.componentDidMount!=null&&l.__h.push(l.componentDidMount);else{if(L&&I.getDerivedStateFromProps==null&&x!==f&&l.componentWillReceiveProps!=null&&l.componentWillReceiveProps(x,D),t.__v==a.__v||!l.__e&&l.shouldComponentUpdate!=null&&l.shouldComponentUpdate(x,l.__s,D)===!1){t.__v!=a.__v&&(l.props=x,l.state=l.__s,l.__d=!1),t.__e=a.__e,t.__k=a.__k,t.__k.some(function(te){te&&(te.__=t)}),ot.push.apply(l.__h,l._sb),l._sb=[],l.__h.length&&i.push(l);break e}l.componentWillUpdate!=null&&l.componentWillUpdate(x,l.__s,D),L&&l.componentDidUpdate!=null&&l.__h.push(function(){l.componentDidUpdate(f,$,v)})}if(l.context=D,l.props=x,l.__P=e,l.__e=!1,U=O.__r,Q=0,L)l.state=l.__s,l.__d=!1,U&&U(t),d=l.render(l.props,l.state,l.context),ot.push.apply(l.__h,l._sb),l._sb=[];else do l.__d=!1,U&&U(t),d=l.render(l.props,l.state,l.context),l.state=l.__s;while(l.__d&&++Q<25);l.state=l.__s,l.getChildContext!=null&&(n=Te(Te({},n),l.getChildContext())),L&&!m&&l.getSnapshotBeforeUpdate!=null&&(v=l.getSnapshotBeforeUpdate(f,$)),ne=d!=null&&d.type===ut&&d.key==null?ba(d.props.children):d,c=ma(e,ct(ne)?ne:[ne],t,a,n,r,s,i,c,p,u),l.base=t.__e,t.__u&=-161,l.__h.length&&i.push(l),T&&(l.__E=l.__=null)}catch(te){if(i.length=_,t.__v=null,p||s!=null){if(te.then){for(t.__u|=p?160:128;c&&c.nodeType==8&&c.nextSibling;)c=c.nextSibling;s!=null&&(s[s.indexOf(c)]=null),t.__e=c}else if(s!=null)for(X=s.length;X--;)Lt(s[X])}else t.__e=a.__e;t.__k==null&&(t.__k=a.__k||[]),te.then||_a(t),O.__e(te,t,a)}}else s==null&&t.__v==a.__v?(t.__k=a.__k,t.__e=a.__e):c=t.__e=ar(a.__e,t,a,n,r,s,i,p,u);return(d=O.diffed)&&d(t),128&t.__u?void 0:c}function _a(e){e&&(e.__c&&(e.__c.__e=!0),e.__k&&e.__k.some(_a))}function ha(e,t,a){for(var n=0;n<a.length;n++)Bt(a[n],a[++n],a[++n]);O.__c&&O.__c(t,e),e.some(function(r){try{e=r.__h,r.__h=[],e.some(function(s){s.call(r)})}catch(s){O.__e(s,r.__v)}})}function ba(e){return typeof e!="object"||e==null||e.__b>0?e:ct(e)?e.map(ba):e.constructor!==void 0?null:Te({},e)}function ar(e,t,a,n,r,s,i,c,p){var u,d,_,l,m,f,$,v=a.props||st,T=t.props,x=t.type;if(x=="svg"?r="http://www.w3.org/2000/svg":x=="math"?r="http://www.w3.org/1998/Math/MathML":r||(r="http://www.w3.org/1999/xhtml"),s!=null){for(u=0;u<s.length;u++)if((m=s[u])&&"setAttribute"in m==!!x&&(x?m.localName==x:m.nodeType==3)){e=m,s[u]=null;break}}if(e==null){if(x==null)return document.createTextNode(T);e=document.createElementNS(r,x,T.is&&T),c&&(O.__m&&O.__m(t,s),c=!1),s=null}if(x==null)v===T||c&&e.data==T||(e.data=T);else{if(s=x=="textarea"&&T.defaultValue!=null?null:s&&lt.call(e.childNodes),!c&&s!=null)for(v={},u=0;u<e.attributes.length;u++)v[(m=e.attributes[u]).name]=m.value;for(u in v)m=v[u],u=="dangerouslySetInnerHTML"?_=m:u=="children"||u in T||u=="value"&&"defaultValue"in T||u=="checked"&&"defaultChecked"in T||tt(e,u,null,m,r);for(u in T)m=T[u],u=="children"?l=m:u=="dangerouslySetInnerHTML"?d=m:u=="value"?f=m:u=="checked"?$=m:c&&typeof m!="function"||v[u]===m||tt(e,u,m,v[u],r);if(d)c||_&&(d.__html==_.__html||d.__html==e.innerHTML)||(e.innerHTML=d.__html),t.__k=[];else if(_&&(e.innerHTML=""),ma(t.type=="template"?e.content:e,ct(l)?l:[l],t,a,n,x=="foreignObject"?"http://www.w3.org/1999/xhtml":r,s,i,s?s[0]:a.__k&&qe(a,0),c,p),s!=null)for(u=s.length;u--;)Lt(s[u]);c&&x!="textarea"||(u="value",x=="progress"&&f==null?e.removeAttribute("value"):f!=null&&(f!==e[u]||x=="progress"&&!f||x=="option"&&f!=v[u])&&tt(e,u,f,v[u],r),u="checked",$!=null&&$!=e[u]&&tt(e,u,$,v[u],r))}return e}function Bt(e,t,a){try{if(typeof e=="function"){var n=typeof e.__u=="function";n&&e.__u(),n&&t==null||(e.__u=e(t))}else e.current=t}catch(r){O.__e(r,a)}}function ga(e,t,a){var n,r;if(O.unmount&&O.unmount(e),(n=e.ref)&&(n.current&&n.current!=e.__e||Bt(n,null,t)),(n=e.__c)!=null){if(n.componentWillUnmount)try{n.componentWillUnmount()}catch(s){O.__e(s,t)}n.base=n.__P=n.__n=null}if(n=e.__k)for(r=0;r<n.length;r++)n[r]&&ga(n[r],t,a||typeof e.type!="function");a||Lt(e.__e),e.__c=e.__=e.__e=void 0}function nr(e,t,a){return this.constructor(e,a)}function $a(e,t,a){var n,r,s,i;t==document&&(t=document.documentElement),O.__&&O.__(e,t),r=(n=typeof a=="function")?null:a&&a.__k||t.__k,s=[],i=[],Nt(t,e=(!n&&a||t).__k=At(ut,null,[e]),r||st,st,t.namespaceURI,!n&&a?[a]:r?null:t.firstChild?lt.call(t.childNodes):null,s,!n&&a?a:r?r.__e:t.firstChild,n,i),ha(s,e,i),e.props.children=null}lt=ot.slice,O={__e:function(e,t,a,n){for(var r,s,i;t=t.__;)if((r=t.__c)&&!r.__)try{if((s=r.constructor)&&s.getDerivedStateFromError!=null&&(r.setState(s.getDerivedStateFromError(e)),i=r.__d),r.componentDidCatch!=null&&(r.componentDidCatch(e,n||{}),i=r.__d),i)return r.__E=r}catch(c){e=c}throw e}},la=0,Zn=function(e){return e!=null&&e.constructor===void 0},rt.prototype.setState=function(e,t){var a;a=this.__s!=null&&this.__s!=this.state?this.__s:this.__s=Te({},this.state),typeof e=="function"&&(e=e(Te({},a),this.props)),e&&Te(a,e),e!=null&&this.__v&&(t&&this._sb.push(t),sa(this))},rt.prototype.forceUpdate=function(e){this.__v&&(this.__e=!0,e&&this.__h.push(e),sa(this))},rt.prototype.render=ut,Ae=[],ca=typeof Promise=="function"?Promise.prototype.then.bind(Promise.resolve()):setTimeout,ua=function(e,t){return e.__v.__b-t.__v.__b},it.__r=0,Et=Math.random().toString(8),at="__d"+Et,Ke="__a"+Et,da=/(PointerCapture)$|Capture$/i,It=0,Dt=ia(!1),Ut=ia(!0),Jn=0;var Ge,Z,zt,va,je=0,Ma=[],ee=O,ya=ee.__b,wa=ee.__r,ka=ee.diffed,Ca=ee.__c,Sa=ee.unmount,xa=ee.__;function dt(e,t){ee.__h&&ee.__h(Z,e,je||t),je=0;var a=Z.__H||(Z.__H={__:[],__h:[]});return e>=a.__.length&&a.__.push({}),a.__[e]}function h(e){return je=1,rr(Da,e)}function rr(e,t,a){var n=dt(Ge++,2);if(n.t=e,!n.__c&&(n.__=[a?a(t):Da(void 0,t),function(c){var p=n.__N?n.__N[0]:n.__[0],u=n.t(p,c);p!==u&&(n.__N=[u,n.__[1]],n.__c.setState({}))}],n.__c=Z,!Z.__f)){var r=function(c,p,u){if(!n.__c.__H)return!0;var d=!1,_=n.__c.props!==c;if(n.__c.__H.__.some(function(m){if(m.__N){d=!0;var f=m.__[0];m.__=m.__N,m.__N=void 0,f!==m.__[0]&&(_=!0)}}),s){var l=s.call(this,c,p,u);return d?l||_:l}return!d||_};Z.__f=!0;var s=Z.shouldComponentUpdate,i=Z.componentWillUpdate;Z.componentWillUpdate=function(c,p,u){if(this.__e){var d=s;s=void 0,r(c,p,u),s=d}i&&i.call(this,c,p,u)},Z.shouldComponentUpdate=r}return n.__N||n.__}function P(e,t){var a=dt(Ge++,3);!ee.__s&&Ot(a.__H,t)&&(a.__=e,a.u=t,Z.__H.__h.push(a))}function Ra(e,t){var a=dt(Ge++,4);!ee.__s&&Ot(a.__H,t)&&(a.__=e,a.u=t,Z.__h.push(a))}function N(e){return je=5,pt(function(){return{current:e}},[])}function pt(e,t){var a=dt(Ge++,7);return Ot(a.__H,t)&&(a.__=e(),a.__H=t,a.__h=e),a.__}function Pe(e,t){return je=8,pt(function(){return e},t)}function Ta(){for(var e;e=Ma.shift();){var t=e.__H;if(e.__P&&t)try{t.__h.some(Ft),t.__h.some(Ea),t.__h=[]}catch(a){t.__h=[],ee.__e(a,e.__v)}}}ee.__b=function(e){Z=null,ya&&ya(e)},ee.__=function(e,t){e&&t.__k&&t.__k.__m&&(e.__m=t.__k.__m),xa&&xa(e,t)},ee.__r=function(e){wa&&wa(e),Ge=0;var t=(Z=e.__c).__H;t&&(zt===Z?(t.__h=[],Z.__h=[],t.__.some(function(a){a.__N&&(a.__=a.__N),a.u=a.__N=void 0})):(t.__h.length&&Ta(),Ge=0)),zt=Z},ee.diffed=function(e){ka&&ka(e);var t=e.__c;t&&t.__H&&(t.__H.__h.length&&(Ma.push(t)!==1&&va===ee.requestAnimationFrame||((va=ee.requestAnimationFrame)||sr)(Ta)),t.__H.__.some(function(a){a.u&&(a.__H=a.u,a.u=void 0)})),zt=Z=null},ee.__c=function(e,t){t.some(function(a){try{a.__h.some(Ft),a.__h=a.__h.filter(function(n){return!n.__||Ea(n)})}catch(n){t.some(function(r){r.__h&&(r.__h=[])}),t=[],ee.__e(n,a.__v)}}),Ca&&Ca(e,t)},ee.unmount=function(e){Sa&&Sa(e);var t,a=e.__c;a&&a.__H&&(a.__H.__.some(function(n){try{Ft(n)}catch(r){t=r}}),a.__H=void 0,t&&ee.__e(t,a.__v))};var Pa=typeof requestAnimationFrame=="function";function sr(e){var t,a=function(){clearTimeout(n),Pa&&cancelAnimationFrame(t),setTimeout(e)},n=setTimeout(a,35);Pa&&(t=requestAnimationFrame(a))}function Ft(e){var t=Z,a=e.__c;typeof a=="function"&&(e.__c=void 0,a()),Z=t}function Ea(e){var t=Z;e.__c=e.__(),Z=t}function Ot(e,t){return!e||e.length!==t.length||t.some(function(a,n){return a!==e[n]})}function Da(e,t){return typeof t=="function"?t(e):t}var Ia=function(e,t,a,n){var r;t[0]=0;for(var s=1;s<t.length;s++){var i=t[s++],c=t[s]?(t[0]|=i?1:2,a[t[s++]]):t[++s];i===3?n[0]=c:i===4?n[1]=Object.assign(n[1]||{},c):i===5?(n[1]=n[1]||{})[t[++s]]=c:i===6?n[1][t[++s]]+=c+"":i?(r=e.apply(c,Ia(e,c,a,["",null])),n.push(r),c[0]?t[0]|=2:(t[s-2]=0,t[s]=r)):n.push(c)}return n},Ua=new Map;function La(e){var t=Ua.get(this);return t||(t=new Map,Ua.set(this,t)),(t=Ia(this,t.get(e)||(t.set(e,t=(function(a){for(var n,r,s=1,i="",c="",p=[0],u=function(l){s===1&&(l||(i=i.replace(/^\s*\n\s*|\s*\n\s*$/g,"")))?p.push(0,l,i):s===3&&(l||i)?(p.push(3,l,i),s=2):s===2&&i==="..."&&l?p.push(4,l,0):s===2&&i&&!l?p.push(5,0,!0,i):s>=5&&((i||!l&&s===5)&&(p.push(s,0,i,r),s=6),l&&(p.push(s,l,0,r),s=6)),i=""},d=0;d<a.length;d++){d&&(s===1&&u(),u(d));for(var _=0;_<a[d].length;_++)n=a[d][_],s===1?n==="<"?(u(),p=[p],s=3):i+=n:s===4?i==="--"&&n===">"?(s=1,i=""):i=n+i[0]:c?n===c?c="":i+=n:n==='"'||n==="'"?c=n:n===">"?(u(),s=1):s&&(n==="="?(s=5,r=i,i=""):n==="/"&&(s<5||a[d][_+1]===">")?(u(),s===3&&(p=p[0]),s=p,(p=p[0]).push(2,0,s),s=0):n===" "||n==="	"||n===`
`||n==="\r"?(u(),s=2):i+=n),s===3&&i==="!--"&&(s=4,p=p[0])}return u(),p})(e)),t),arguments,[])).length>1?t:t[0]}var o=La.bind(At);me();function Ba(e){let t=e,a=new Set;return{get:()=>t,set(n){t=n,a.forEach(r=>r(t))},update(n){this.set(n(t))},subscribe(n){return a.add(n),()=>a.delete(n)}}}function J(e){let[t,a]=h(e.get());return P(()=>e.subscribe(a),[e]),t}var A=Ba({user:null,csrfToken:null,ready:!1}),_t=Ba([]),lr=0;function w(e,{actionLabel:t,onAction:a,timeoutMs:n=5e3}={}){let r=++lr;return _t.update(s=>[...s,{id:r,message:e,actionLabel:t,onAction:a}]),n&&setTimeout(()=>ht(r),n),r}function ht(e){_t.update(t=>t.filter(a=>a.id!==e))}function We(e){try{return decodeURIComponent(e)}catch{return e}}function za(e){return{sort:e.get("sort")||"uploaded_at_desc",game:e.get("game")||"",q:e.get("q")||""}}var cr=["login","resetPassword","public","publicLibrary","publicGame","publicUser","about","games"];function bt(e){return cr.includes(e)}function Fa(e,t){return!t&&!bt(e)}var ur={publicLibrary:"feed",publicGame:"feed",games:"games",library:"library",clip:"library",admin:"admin",profile:"profile"};function Gt(e){return ur[e?.name]||""}function Oa(e){return e?.name==="publicLibrary"&&e.surface==="search"?"search":Gt(e)}function Ye(e,t){let a=new URLSearchParams(t||""),n=e;return n.startsWith("/c/")?{name:"public",shareId:We(n.slice(3))}:n==="/"||n==="/public"||n==="/search"?{name:"publicLibrary",query:za(a),surface:n==="/search"?"search":"feed"}:n.startsWith("/game/")?{name:"publicGame",game:We(n.slice(6)),query:za(a)}:n==="/about"?{name:"about"}:n==="/games"?{name:"games"}:n.startsWith("/u/")?{name:"publicUser",username:We(n.slice(3))}:n==="/library"?{name:"library"}:n.startsWith("/clip/")?{name:"clip",clipId:We(n.slice(6))}:n==="/admin/game-categories"?{name:"admin",tab:"categories"}:n.startsWith("/admin/game-categories/")?{name:"admin",tab:"categories",categoryId:We(n.slice(23))}:n==="/admin"?{name:"admin",tab:a.get("tab")||"overview"}:n==="/account"?{name:"account"}:n==="/profile"?{name:"profile"}:n==="/login"?{name:"login",returnTo:a.get("return_to")}:n==="/reset-password"?{name:"resetPassword",token:a.get("token")||"",invite:a.get("invite")==="1"}:{name:"publicLibrary"}}var Vt=new Set,Ht="push";function qa(){return Ht==="pop"}function K(e){Ht="push",window.history.pushState({},"",e),Ga(),window.scrollTo(0,0)}function Ga(){let{pathname:e,search:t}=window.location,a=Ye(e,t);Vt.forEach(n=>n(a))}typeof window<"u"&&window.addEventListener("popstate",()=>{Ht="pop",Ga()});function Va(){let[e,t]=h(()=>Ye(window.location.pathname,window.location.search));return P(()=>(Vt.add(t),()=>Vt.delete(t)),[]),e}function Ha(e){let t=e.target.closest("a[href^='/']");!t||t.target||e.metaKey||e.ctrlKey||e.shiftKey||e.altKey||(e.preventDefault(),K(t.getAttribute("href")))}var Ka={alert:'<path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z"/><path d="M12 9v4"/><path d="M12 17h.01"/>',arrowLeft:'<path d="m15 18-6-6 6-6"/><path d="M9 12h12"/>',clipboard:'<rect width="8" height="4" x="8" y="2" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>',copy:'<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',external:'<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>',edit:'<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>',fastForward:'<path d="m13 19 9-7-9-7v14Z"/><path d="m2 19 9-7-9-7v14Z"/>',film:'<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M7 3v18"/><path d="M17 3v18"/><path d="M3 8h4"/><path d="M3 16h4"/><path d="M17 8h4"/><path d="M17 16h4"/>',fullscreen:'<path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/><path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/>',globe:'<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 0 20"/><path d="M12 2a15.3 15.3 0 0 0 0 20"/>',home:'<path d="m3 10 9-7 9 7"/><path d="M5 8.5V20a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5"/><path d="M9 22V12h6v10"/>',info:'<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>',library:'<path d="m16 6 4 14"/><path d="M12 6v14"/><path d="M8 8v12"/><path d="M4 4v16"/>',lock:'<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',logOut:'<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><path d="m16 17 5-5-5-5"/><path d="M21 12H9"/>',menu:'<path d="M4 6h16"/><path d="M4 12h16"/><path d="M4 18h16"/>',message:'<path d="M21 15a4 4 0 0 1-4 4H8l-5 3V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4Z"/>',notepad:'<path d="M8 2v4"/><path d="M16 2v4"/><path d="M3 10h18"/><path d="M6 4h12a3 3 0 0 1 3 3v12a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3Z"/><path d="M8 14h8"/><path d="M8 18h5"/>',pause:'<path d="M8 5v14"/><path d="M16 5v14"/>',play:'<path d="m8 5 11 7-11 7V5Z"/>',plus:'<path d="M5 12h14"/><path d="M12 5v14"/>',check:'<path d="M20 6 9 17l-5-5"/>',refresh:'<path d="M21 12a9 9 0 0 1-15.5 6.3L3 16"/><path d="M3 21v-5h5"/><path d="M3 12A9 9 0 0 1 18.5 5.7L21 8"/><path d="M21 3v5h-5"/>',rewind:'<path d="m11 19-9-7 9-7v14Z"/><path d="m22 19-9-7 9-7v14Z"/>',save:'<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2Z"/><path d="M17 21v-8H7v8"/><path d="M7 3v5h8"/>',search:'<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',server:'<rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>',skipBack:'<path d="M19 20 9 12l10-8v16Z"/><path d="M5 19V5"/>',skipForward:'<path d="m5 4 10 8-10 8V4Z"/><path d="M19 5v14"/>',shield:'<path d="M20 13c0 5-3.5 7.5-7.7 8.8a1 1 0 0 1-.6 0C7.5 20.5 4 18 4 13V5l8-3 8 3v8Z"/>',sliders:'<path d="M4 21v-7"/><path d="M4 10V3"/><path d="M12 21v-9"/><path d="M12 8V3"/><path d="M20 21v-5"/><path d="M20 12V3"/><path d="M2 14h4"/><path d="M10 8h4"/><path d="M18 16h4"/>',theater:'<rect width="20" height="14" x="2" y="5" rx="2"/><path d="M6 9h12"/><path d="M6 15h12"/>',trash:'<path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="m19 6-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/>',upload:'<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m17 8-5-5-5 5"/><path d="M12 3v12"/>',user:'<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>',users:'<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.9"/><path d="M16 3.1a4 4 0 0 1 0 7.8"/>',volume2:'<path d="M11 5 6 9H2v6h4l5 4V5Z"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a9 9 0 0 1 0 14"/>',volumeX:'<path d="M11 5 6 9H2v6h4l5 4V5Z"/><path d="m22 9-6 6"/><path d="m16 9 6 6"/>',x:'<path d="M18 6 6 18"/><path d="m6 6 12 12"/>'};function S(e,{size:t=18}={}){return o`<svg viewBox="0 0 24 24" width=${t} height=${t} fill="none"
    stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"
    aria-hidden="true" dangerouslySetInnerHTML=${{__html:Ka[e]||""}} />`}function Kt(e){if(!e||typeof e!="string")return"";if(e.startsWith("/"))return e;try{let t=new URL(e,window.location.origin);if(t.origin===window.location.origin)return`${t.pathname}${t.search}`}catch{return""}return""}function dr(e){let t=Kt(e?.avatar_url);if(!t)return"";let a=e.updated_at||"";if(!a)return t;let n=t.includes("?")?"&":"?";return`${t}${n}v=${encodeURIComponent(a)}`}function pr(e){return(e||"C").trim().slice(0,1).toUpperCase()||"C"}function Ne({user:e,size:t=40,className:a=""}){let n=dr(e),r=`width:${t}px;height:${t}px;font-size:${Math.round(t*.4)}px`;if(n)return o`<img class=${`user-avatar ${a}`} style=${r} src=${n} alt="" />`;let s=e?.display_name||e?.username;return o`<div class=${`user-avatar user-avatar-fallback ${a}`} style=${r} aria-hidden="true">
    ${pr(s)}
  </div>`}function mr(e){return e?.query?.q||""}function fr(e,t){let a=new URLSearchParams,n=String(t||"").trim(),r=e?.name==="publicGame"?e.game:e?.query?.game||"";n&&a.set("q",n),r&&a.set("game",r);let s=a.toString();return s?`/search?${s}`:"/search"}function ja({active:e,route:t}){let{user:a}=J(A),[n,r]=h(!1),s=N(null),i=mr(t),[c,p]=h(i);P(()=>{p(i)},[i]);let u=a?.role==="admin"||a?.role==="owner";P(()=>{if(!n)return;let l=f=>{s.current?.contains(f.target)||r(!1)},m=f=>{f.key==="Escape"&&r(!1)};return document.addEventListener("pointerdown",l),document.addEventListener("keydown",m),()=>{document.removeEventListener("pointerdown",l),document.removeEventListener("keydown",m)}},[n]);let d=[["feed","/","Feed"],["library","/library","Library",!!a],["games","/games","Games"],["admin","/admin","Admin",u]].filter(([,,,l])=>l!==!1),_=l=>{l.preventDefault(),l.currentTarget.elements.q.blur(),K(fr(t,c))};return o`<header class="topbar">
    <a class="wordmark" href="/" aria-label="Clipline home">
      <img src="/clipline-icon.svg" alt="" width="24" height="24" />
      <span class="wordmark-text">CLIP<span class="wordmark-accent">LINE</span></span>
    </a>
    <nav class="topnav" aria-label="Primary">
      ${d.map(([l,m,f])=>o`
        <a class=${l===e?"topnav-on":""} href=${m}>${f}</a>`)}
    </nav>
    <form class=${`topsearch ${t.surface==="search"?"on-search":""}`} role="search" onSubmit=${_}>
      <input class="input" type="search" name="q" enterkeyhint="search" value=${c}
        onInput=${l=>p(l.target.value)} placeholder="Search clips, games, players…" aria-label="Search" />
      <button type="submit" class="btn btn-primary" aria-label="Search clips">${S("search")}</button>
    </form>
    ${a?o`<div class="avatar-wrap" ref=${s}>
          <button class="avatar-btn" aria-label="Account menu" aria-haspopup="menu" aria-expanded=${n}
            onClick=${()=>r(!n)}>
            <${Ne} user=${a} size=${28} />
          </button>
          ${n&&o`<div class="menu" role="menu" onClick=${()=>r(!1)}>
            <a role="menuitem" href="/profile">Profile</a>
            <a role="menuitem" href="/account">Account</a>
            ${u&&o`<a role="menuitem" href="/admin">Admin</a>`}
            <button role="menuitem" class="menu-danger" onClick=${_r}>Sign out</button>
          </div>`}
        </div>`:o`<a class="btn" href="/login">${S("lock",{size:14})} Sign in</a>`}
  </header>`}async function _r(){let{api:e,setCsrfToken:t}=await Promise.resolve().then(()=>(me(),Na));try{await e("/api/v1/auth/logout",{method:"POST"})}catch{}t(null),A.set({user:null,csrfToken:null,ready:!0}),K("/login")}var hr=[["feed","/","home","Feed",!0],["games","/games","globe","Games",!0],["library","/library","library","Library","auth"],["search","/search","search","Search",!0],["profile","/profile","user","Profile","auth"]];function br(e){return hr.filter(([,,,,t])=>t!=="auth"||!!e)}function Wa({active:e}){let{user:t}=J(A),a=br(t);return o`<nav class="tabbar" aria-label="Primary">
    ${a.map(([n,r,s,i])=>o`
      <a class=${n===e?"tab-on":""} href=${r} aria-current=${n===e?"page":void 0}>
        ${S(s,{size:21})}<span>${i}</span></a>`)}
  </nav>`}function Ya(){let e=J(_t);return o`<div class="toasts" role="status" aria-live="polite">
    ${e.map(t=>o`<div class="toast" key=${t.id}>
      <span>${t.message}</span>
      ${t.actionLabel&&o`<button class="toast-action"
        onClick=${()=>{t.onAction?.(),ht(t.id)}}>${t.actionLabel}</button>`}
      <button class="toast-x" aria-label="Dismiss" onClick=${()=>ht(t.id)}>✕</button>
    </div>`)}
  </div>`}me();me();function ze(e,t,a=null){let n=e!=null,[r,s]=h(()=>({key:e,data:a,error:null,loading:n}));P(()=>{if(!n){s({key:e,data:a,error:null,loading:!1});return}let c=new AbortController;return s({key:e,data:a,error:null,loading:!0}),Promise.resolve().then(()=>t(c.signal)).then(p=>{s(u=>u.key===e?{key:e,data:p,error:null,loading:!1}:u)}).catch(p=>{p?.name!=="AbortError"&&s(u=>u.key===e?{key:e,data:a,error:p,loading:!1}:u)}),()=>c.abort()},[e,t]);let i=Pe(c=>{s(p=>{if(p.key!==e)return p;let u=typeof c=="function"?c(p.data):c;return{...p,data:u}})},[e]);return r.key!==e?{data:a,error:null,loading:n,setData:i}:{data:r.data,error:r.error,loading:r.loading,setData:i}}function he(e,t=0,a=null){let n=Pe(r=>C(e,{signal:r}),[e]);return ze(`${e}\0${t}`,n,a)}function re(e){if(!e)return"Unknown";let t=new Date(e);return Number.isNaN(t.getTime())?"Unknown":new Intl.DateTimeFormat(void 0,{dateStyle:"medium",timeStyle:"short"}).format(t)}function Re(e){if(e==null)return"Unknown";let t=Math.max(0,Math.round(Number(e)/1e3)),a=Math.floor(t/60),n=t%60;return`${a}:${String(n).padStart(2,"0")}`}function gt(e){if(!e)return"Unknown";let t=new Date(e);if(Number.isNaN(t.getTime()))return"Unknown";let a=Math.min(0,t.getTime()-Date.now());if(Math.abs(a)<1e3)return"just now";let n=[["year",365*24*60*60*1e3],["month",720*60*60*1e3],["week",10080*60*1e3],["day",1440*60*1e3],["hour",3600*1e3],["minute",60*1e3],["second",1e3]],[r,s]=n.find(([,c])=>Math.abs(a)>=c)||n[n.length-1],i=-Math.floor(Math.abs(a)/s);return new Intl.RelativeTimeFormat(void 0,{numeric:"always"}).format(i,r)}function j(e){if(e==null)return"Unknown";let t=Number(e);if(!Number.isFinite(t))return"Unknown";let a=["B","KiB","MiB","GiB","TiB"],n=t,r=0;for(;n>=1024&&r<a.length-1;)n/=1024,r+=1;return`${n.toFixed(r===0?0:1)} ${a[r]}`}function Fe(e){let t=Number(e||0),a=Number.isFinite(t)&&t>0?Math.floor(t):0;return`${new Intl.NumberFormat(void 0,{notation:a>=1e4?"compact":"standard"}).format(a)} view${a===1?"":"s"}`}function Ee(e){return`/api/v1/public/clips/${encodeURIComponent(e.share_id)}/thumbnail`}function jt(e){return`/api/v1/clips/${encodeURIComponent(e.id)}/thumbnail`}function $t(e){return`/api/v1/clips/${encodeURIComponent(e.id)}/media`}function Za(e){return`/api/v1/clips/${encodeURIComponent(e.id)}/poster`}function vt(e){return`/api/v1/public/clips/${encodeURIComponent(e.share_id)}/poster`}function Ve(e){return`/api/v1/public/clips/${encodeURIComponent(e.share_id)}/media`}function Ze(e,t,a){if(e)try{return`${t}${new URL(e).pathname}`}catch{}return a?`${t}/c/${encodeURIComponent(a)}`:null}var yt=null;function Ja(e){yt?.(),yt=e}function Qa(e){yt===e&&(yt=null)}var gr=()=>window.matchMedia("(pointer: fine)").matches&&!window.matchMedia("(prefers-reduced-motion: reduce)").matches&&!navigator.connection?.saveData;function Xa({src:e,poster:t,alt:a=""}){let[n,r]=h(!1),[s,i]=h(0),c=N(null),p=N(null),u=N(!0),d=N(),_=()=>{u.current&&(clearTimeout(c.current),r(!1),i(0))};d.current=_;let l=()=>{!e||!gr()||(c.current=setTimeout(()=>{u.current&&(Ja(d.current),r(!0))},300))},m=f=>{let $=f.target;$.duration&&i($.currentTime/$.duration)};return P(()=>()=>{u.current=!1,clearTimeout(c.current),Qa(d.current)},[]),o`<span class="hover-preview" onPointerEnter=${l} onPointerLeave=${_}>
    ${n?o`<video ref=${p} src=${e} poster=${t} muted loop autoplay
          playsinline preload="none" onTimeUpdate=${m} />`:o`<img src=${t} alt=${a} loading="lazy" />`}
    ${n&&o`<span class="preview-scrub"><span style=${`width:${s*100}%`} /></span>`}
  </span>`}function Wt(e){return e.owner?.display_name||e.owner?.username||e.owner_username||e.author_name||e.author_username||null}function $r(e){return e.owner?.username||e.owner_username||e.author_username||null}function He({clip:e,href:t,selectable:a=!1,selected:n=!1,onToggleSelect:r,showVisibility:s=!1,showAuthor:i=!1}){let c=Wt(e),p=$r(e),u=[e.game_name&&o`<em>${e.game_display_name||e.game_name}</em>`,i&&c&&(p?o`<a class="card-author" href=${`/u/${encodeURIComponent(p)}`}>${c}</a>`:c),e.view_count!=null&&Fe(e.view_count),e.uploaded_at&&gt(e.uploaded_at)].filter(Boolean);return o`<article class=${`clip-card ${n?"is-selected":""} ${a?"is-selectable":""}`}>
    <a class="card-thumb" href=${t} tabindex="-1" aria-hidden="true">
      <${Xa} src=${e.media_url} poster=${e.thumbnail_url} />
      ${e.duration_ms!=null&&o`<span class="dur-pill">${Re(e.duration_ms)}</span>`}
      ${s&&o`<span class=${`badge badge-${e.visibility} card-vis`}>${e.visibility}</span>`}
    </a>
    ${a&&o`<label class="card-check">
      <input type="checkbox" checked=${n} aria-label=${`Select ${e.title}`}
        onChange=${()=>r?.(e.id)} />
    </label>`}
    <h3 class="card-title"><a href=${t}>${e.title}</a></h3>
    <p class="card-meta">${u.map((d,_)=>o`${_>0&&" \xB7 "}${d}`)}</p>
  </article>`}function se({name:e="film",title:t,body:a,action:n}){return o`<div class="empty">
    <div class="empty-icon">${S(e,{size:28})}</div>
    <h3>${t}</h3>
    ${a&&o`<p>${a}</p>`}
    ${n}
  </div>`}var vr=[["uploaded_at_desc","Uploaded newest"],["uploaded_at_asc","Uploaded oldest"],["recorded_at_desc","Recorded newest"],["recorded_at_asc","Recorded oldest"],["created_at_desc","Created newest"],["created_at_asc","Created oldest"],["duration_desc","Duration longest"],["duration_asc","Duration shortest"],["title_asc","Title A-Z"],["title_desc","Title Z-A"]],yr=6,wr=60,kr=/^[0-9A-HJKMNP-TV-Z]{26}$/i;function Cr(e){return kr.test(String(e||"").trim())}function tn(e){let t=new URLSearchParams;return t.set("page_size",String(wr)),e.sort!=="uploaded_at_desc"&&t.set("sort",e.sort),e.game&&t.set(Cr(e.game)?"game_category_id":"game",e.game),e.q&&t.set("q",e.q),e.cursor&&t.set("cursor",e.cursor),t}function en(e){return e?.game_display_name||e?.game_name||"No game"}function Sr(e,t,a=yr){let n=[...e||[]].sort((_,l)=>(l.clip_count||0)-(_.clip_count||0)),r=n.slice(0,a),s=String(t||"").trim(),i=s&&r.some(_=>_.category_id===s),c=s&&!i?n.find(_=>_.category_id===s)||{category_id:s,clip_count:0}:null,p=c?[c,...r]:r,u=new Set(p.map(_=>_.category_id)),d=n.filter(_=>!u.has(_.category_id)).length;return{chips:p,extraGameCount:d}}var Be=null;function xr(e,t,a,n){let[r,s]=h(()=>n?{key:e,clips:n.clips,next:n.next,error:null}:{key:e,clips:[],next:void 0,error:null}),i=N(null),c=r.key===e?r:{key:e,clips:[],next:void 0,error:null},p=c.next===void 0?a?.next_cursor||null:c.next,u=Pe(()=>{if(!p||i.current===e)return;let d=e;i.current=d;let _=()=>{i.current===d&&(i.current=null)};C(`/api/v1/public/clips?${tn({...t,cursor:p})}`).then(l=>{_(),s(m=>({key:d,clips:[...m.key===d?m.clips:[],...l?.clips||[]],next:l?.next_cursor||null,error:null}))},l=>{_(),s(m=>({...m.key===d?m:{key:d,clips:[]},next:p,error:l}))})},[e,p]);return{clips:c.clips,next:p,hasMore:!!p,error:c.error,loadMore:u}}function Tr({onVisible:e}){let t=N(null);return P(()=>{if(!t.current||typeof IntersectionObserver>"u")return;let a=new IntersectionObserver(n=>{n.some(r=>r.isIntersecting)&&e()},{rootMargin:"800px 0px"});return a.observe(t.current),()=>a.disconnect()},[e]),o`<div ref=${t} class="feed-more" aria-hidden="true"></div>`}function Zt({route:e}){let t={sort:"uploaded_at_desc",q:"",...e.query,game:e.name==="publicGame"?e.game:e.query?.game||""},a=`/api/v1/public/clips?${tn(t)}`,[n]=h(()=>qa()&&Be?.key===a&&Be.writes===ft()?Be:null),r=n?.key===a?n:null,{data:s,error:i}=he(a,0,r?.firstPage||null),c=xr(a,t,s,r);Ra(()=>{r&&window.scrollTo(0,r.scrollY)},[]),P(()=>{if(!s)return;let v=Be?.key===a?Be.scrollY:0;Be={key:a,firstPage:s,clips:c.clips,next:c.next,scrollY:v,writes:ft()}},[a,s,c.clips,c.next]),P(()=>{let v=()=>{Be?.key===a&&(Be.scrollY=window.scrollY)};return window.addEventListener("scroll",v,{passive:!0}),()=>window.removeEventListener("scroll",v)},[a]);let{data:p}=he("/api/v1/public/games",0,{games:[]}),u=p?.games||[],d=v=>K(Rr({...t,...v}));if(i)return o`<main class="page">
      <${se} name="alert" title="Couldn't load the feed" body=${i.message} />
    </main>`;let _=s?.clips&&[...s.clips,...c.clips],l=!!(t.game||t.q),m=!l,{chips:f,extraGameCount:$}=Sr(u,t.game);return o`<main class="page">
    ${_==null?o`<${Mr} />`:_.length===0?o`<${se} name="film"
          title=${l?"No clips match this filter":"No public clips yet"}
          body=${l?"Try a different game, search, or clear your filters.":"Clips shared as public from a library will show up here."}
          action=${l&&o`<a class="btn" href="/">Clear filters</a>`} />`:o`
        ${m?Pr(_):""}
        <div class="feed-toolbar">
          <h2>Latest uploads</h2>
          <select class="input" aria-label="Sort clips" value=${t.sort} onChange=${v=>d({sort:v.target.value})}>
            ${vr.map(([v,T])=>o`<option value=${v}>${T}</option>`)}
          </select>
          <div class="chips">
            <button class=${`chip ${t.game?"":"chip-on"}`} onClick=${()=>d({game:""})}>All</button>
            ${f.map(v=>o`<button
              class=${`chip ${t.game===v.category_id?"chip-on":""}`}
              onClick=${()=>d({game:v.category_id})}>${v.display_name}</button>`)}
            ${$>0&&o`<a class="chip" href="/games">+${$}</a>`}
          </div>
        </div>
        <div class="card-grid">
          ${(m?_.slice(4):_).map(v=>o`<${He} clip=${{...v,thumbnail_url:Ee(v),media_url:Ve(v)}}
              href=${Yt(v)} showAuthor />`)}
        </div>
        ${c.error?o`<div class="feed-more">
              <span class="muted">Couldn't load more clips.</span>
              <button class="btn" type="button" onClick=${c.loadMore}>Retry</button>
            </div>`:c.hasMore&&o`<${Tr} onVisible=${c.loadMore} />`}
      `}
  </main>`}function Pr(e){let[t,...a]=e,n=a.slice(0,3);return o`<p class="kicker">Now playing on this server</p>
    <section class="hero">
      <a class="hero-main" href=${Yt(t)}>
        <img src=${vt(t)} alt="" loading="lazy" />
        <span class="hero-caption"><span class="hero-title">▶ ${t.title}</span><span class="hero-game">${en(t)} · ${Re(t.duration_ms)}</span></span>
      </a>
      <div class="hero-side">
        ${n.map(r=>o`<a class="hero-row" href=${Yt(r)}>
            <span class="hero-thumb">
              <img src=${Ee(r)} alt="" loading="lazy" />
              <span class="dur-pill">${Re(r.duration_ms)}</span>
            </span>
            <span class="hero-copy"><b>${r.title}</b>
              <small>${Wt(r)} · ${en(r)} · ${Fe(r.view_count)}</small></span>
          </a>`)}
      </div>
    </section>`}function Mr({count:e=8}){return o`<div class="card-grid">
    ${Array.from({length:e},(t,a)=>o`<div class="clip-card" key=${a}>
      <div class="skeleton-thumb"></div>
      <div class="skeleton-line"></div>
      <div class="skeleton-line is-short"></div>
    </div>`)}
  </div>`}function Yt(e){return`/c/${encodeURIComponent(e.share_id)}`}function Rr({sort:e="uploaded_at_desc",game:t="",q:a=""}={}){let n=new URLSearchParams,r=e||"uploaded_at_desc",s=String(t||"").trim(),i=String(a||"").trim();if(r!=="uploaded_at_desc"&&n.set("sort",r),i)return n.set("q",i),s&&n.set("game",s),`/search?${n.toString()}`;if(s){let p=n.toString();return`/game/${encodeURIComponent(s)}${p?`?${p}`:""}`}let c=n.toString();return c?`/search?${c}`:"/"}function an(){let{data:e,error:t}=he("/api/v1/public/games"),a=e?.games??null;return t?o`<main class="page">
      <${se} name="alert" title="Couldn't load games" body=${t.message} />
    </main>`:o`<main class="page">
    <p class="kicker">Browse by game</p>
    ${a==null?o`<div class="game-grid">
          ${Array.from({length:6},(n,r)=>o`<div class="game-tile is-loading" key=${r}>
            <div class="skeleton-thumb"></div>
          </div>`)}
        </div>`:a.length===0?o`<${se} name="film" title="No games yet"
          body="Once clips are shared as public, their games will show up here." />`:o`<div class="game-grid">
          ${a.map(n=>o`<a class="game-tile" href=${`/game/${encodeURIComponent(n.category_id)}`}>
            ${n.thumbnail_url?o`<img src=${n.thumbnail_url} alt="" loading="lazy" />`:o`<div class="game-tile-fallback">${(n.display_name||"?")[0].toUpperCase()}</div>`}
            <div class="game-tile-body">
              <b>${n.display_name}</b>
              <small>${n.clip_count} clip${n.clip_count===1?"":"s"}</small>
            </div>
          </a>`)}
        </div>`}
  </main>`}me();function nn({trigger:e,content:t,onClose:a,label:n,panelClass:r=""}){let[s,i]=h(!1),c=N(null),p=N(null),u=N(null),d=()=>{i(!1),a?.()},_=()=>{if(s){d();return}u.current=document.activeElement,i(!0)};return P(()=>{if(!s)return;let l=$=>{c.current?.contains($.target)||d()},m=$=>{$.key==="Escape"&&d()};return document.addEventListener("pointerdown",l),document.addEventListener("keydown",m),p.current?.querySelector("input, select, textarea, button, a[href], [tabindex]")?.focus(),()=>{document.removeEventListener("pointerdown",l),document.removeEventListener("keydown",m),u.current?.focus?.()}},[s]),o`<div class="popover-wrap" ref=${c}>
    ${e({open:s,toggle:_})}
    ${s&&o`<div class=${`popover ${r}`} ref=${p} role="dialog" aria-label=${n||"Filters"}>
      ${t}
    </div>`}
  </div>`}function rn({count:e,busy:t=!1,onPublic:a,onPrivate:n,onCopyLinks:r,onDelete:s,onClear:i}){return e?o`<div class="bulkbar" role="toolbar" aria-label="Bulk actions" aria-busy=${t?"true":"false"}>
    <b>${e} selected</b>
    <button class="btn" disabled=${t} onClick=${a}>Make public</button>
    <button class="btn" disabled=${t} onClick=${n}>Make private</button>
    <button class="btn" disabled=${t} onClick=${r}>Copy links</button>
    <button class="btn btn-danger" disabled=${t} onClick=${s}>Delete</button>
    <button class="btn bulk-x" disabled=${t} aria-label="Clear selection" onClick=${i}>✕</button>
  </div>`:null}function be({open:e,title:t,body:a,confirmLabel:n="Confirm",onConfirm:r,onCancel:s,danger:i=!1,confirmDisabled:c=!1}){let p=N(null),u=N(null);return P(()=>{let d=p.current;d&&(e&&!d.open?(d.showModal(),u.current?.focus()):!e&&d.open&&d.close())},[e]),o`<dialog ref=${p} class="confirm-dialog" aria-labelledby="confirm-dialog-title"
    onCancel=${d=>{d.preventDefault(),s?.()}}
    onClose=${()=>e&&s?.()}>
    ${e&&o`<div class="confirm-dialog-body">
      <h2 id="confirm-dialog-title">${t}</h2>
      ${a&&o`<p>${a}</p>`}
      <div class="confirm-dialog-actions">
        <button type="button" class="btn" onClick=${s}>Cancel</button>
        <button type="button" ref=${u} class=${`btn ${i?"btn-danger":"btn-primary"}`}
          disabled=${c} onClick=${r}>${n}</button>
      </div>
    </div>`}
  </dialog>`}var on="clipline.libraryView",Er=[["uploaded_at_desc","Uploaded newest"],["uploaded_at_asc","Uploaded oldest"],["recorded_at_desc","Recorded newest"],["recorded_at_asc","Recorded oldest"],["updated_at_desc","Updated newest"],["updated_at_asc","Updated oldest"],["created_at_desc","Created newest"],["created_at_asc","Created oldest"],["duration_desc","Duration longest"],["duration_asc","Duration shortest"],["size_desc","Size largest"],["size_asc","Size smallest"],["title_asc","Title A-Z"],["title_desc","Title Z-A"]],wt={title:["title_asc","title_desc"],size:["size_asc","size_desc"],duration:["duration_asc","duration_desc"],uploaded:["uploaded_at_asc","uploaded_at_desc"]},Dr=["visibility","status","source_type","from","to","min_duration_seconds","max_duration_seconds","min_size_mib","max_size_mib"],St={sort:"uploaded_at_desc",page:1,game:"",source_type:"",visibility:"",status:"",q:"",from:"",to:"",min_duration_seconds:"",max_duration_seconds:"",min_size_mib:"",max_size_mib:""};function kt(e){if(e===""||e==null)return null;let t=Number(e);return Number.isFinite(t)?t:null}function Ur(e){let t=new URLSearchParams;t.set("sort",e.sort||St.sort),t.set("page_size","100"),t.set("page",String(Math.max(1,Number(e.page||1)))),e.game&&t.set("game_category_id",e.game);for(let i of["source_type","visibility","status","q"])e[i]&&t.set(i,e[i]);e.from&&t.set("from",new Date(`${e.from}T00:00:00`).toISOString()),e.to&&t.set("to",new Date(`${e.to}T23:59:59.999`).toISOString());let a=kt(e.min_duration_seconds);a!=null&&t.set("min_duration_ms",String(Math.round(a*1e3)));let n=kt(e.max_duration_seconds);n!=null&&t.set("max_duration_ms",String(Math.round(n*1e3)));let r=kt(e.min_size_mib);r!=null&&t.set("min_size_bytes",String(Math.round(r*1024*1024)));let s=kt(e.max_size_mib);return s!=null&&t.set("max_size_bytes",String(Math.round(s*1024*1024))),t}function Ir(e){return Dr.reduce((t,a)=>t+(e[a]?1:0),0)}function Lr(e,t=6){let a=new Map;for(let n of e){let r=n.game_category_id||n.game_name;if(!r)continue;let s=a.get(r)||{count:0,label:n.game_display_name||r,iconUrl:n.game_icon_url||null};s.count+=1,!s.iconUrl&&n.game_icon_url&&(s.iconUrl=n.game_icon_url),a.set(r,s)}return Array.from(a,([n,r])=>({game:n,count:r.count,label:r.label,...r.iconUrl?{icon_url:r.iconUrl}:{}})).sort((n,r)=>r.count-n.count||n.label.localeCompare(r.label)).slice(0,t)}function sn(e,t,{verb:a,allFailedMessage:n}){let r=e.filter(i=>!t.some(c=>c.id===i));if(!t.length)return{succeeded:r,message:null};let s=t.length===e.length?t[0]?.message||n:`Couldn't ${a} ${t.length} of ${e.length} clips.`;return{succeeded:r,message:s}}function Ar(e,t){return(e||[]).map(a=>Ze(a.public_url,t,a.public_share_id)).filter(Boolean)}function Nr(){try{return localStorage.getItem(on)==="rows"?"rows":"grid"}catch{return"grid"}}function ln(){let[e,t]=h(Nr),[a,n]=h(St),[r,s]=h(St.q),[i,c]=h(new Set),[p,u]=h(!1),[d,_]=h(!1),[l,m]=h(0),f=Ur(a),$=Math.max(1,Number(a.page||1)),v=new URLSearchParams(f);v.delete("page");let T=`${v}:${l}`,x=N({key:T,pages:new Map});x.current.key!==T&&(x.current={key:T,pages:new Map});let L=x.current.pages.get($);L&&f.set("cursor",L);let W=`/api/v1/clips/page?${f}`,{data:D,error:U,setData:Q}=he(W,l);D?.next_cursor&&x.current.pages.set($+1,D.next_cursor);let ne=new URLSearchParams(v);ne.delete("sort"),ne.delete("page_size");let X=`/api/v1/clips/totals?${ne}`,I=N(new Map),te=Pe(async y=>{let M=I.current.get(X);if(M&&M.tick===l&&Date.now()-M.at<3e4)return M.data;let B=await C(X,{signal:y});return y.aborted||(I.current.size>=20&&I.current.clear(),I.current.set(X,{at:Date.now(),tick:l,data:B})),B},[X,l]),{data:fe,error:we}=ze(`${X}:${l}:${$}`,te),oe=D&&{...D,total:fe?.total,total_size_bytes:fe?.total_size_bytes},ve=N(!1),_e=N(null);P(()=>()=>clearTimeout(_e.current),[]),P(()=>c(new Set),[W,l]);let ae=y=>{t(y);try{localStorage.setItem(on,y)}catch{}},de=()=>m(y=>y+1),ie=y=>{ve.current=y,u(y)},ke=y=>{let M=y.target.value;s(M),clearTimeout(_e.current),_e.current=setTimeout(()=>{n(B=>({...B,q:M,page:1}))},300)},Y=y=>M=>{let B=M.target.value;n(F=>({...F,[y]:B,page:1}))},De=()=>{n(y=>({...y,page:1,visibility:"",status:"",source_type:"",from:"",to:"",min_duration_seconds:"",max_duration_seconds:"",min_size_mib:"",max_size_mib:""}))},pe=y=>n(M=>({...M,game:M.game===y?"":y,page:1})),xe=y=>n(M=>({...M,sort:y,page:1})),Ue=y=>n(M=>({...M,page:Math.max(1,y)})),Ie=y=>{c(M=>{let B=new Set(M);return B.has(y)?B.delete(y):B.add(y),B})};function ge(y,M){Q(B=>B&&{...B,clips:B.clips.map(F=>F.id===y?{...F,...M}:F)})}function k(y,M){let B=new Set(y);Q(F=>F&&{...F,clips:F.clips.map(ce=>B.has(ce.id)?{...ce,...M}:ce)})}async function g(y){if(ve.current)return;let M=Array.from(i);if(!M.length)return;let B=oe?.clips||[],F=new Map(M.map(q=>[q,B.find(G=>G.id===q)]));ie(!0),k(M,{visibility:y});let ce=[],Ce=new Map;try{try{let $e=await C("/api/v1/clips/bulk-visibility",{method:"POST",body:{ids:M,visibility:y}});for(let H of $e.clips){let na={visibility:H.visibility,public_url:H.public_url,public_share_id:H.public_share_id};ge(H.id,na),Ce.set(H.id,na)}}catch($e){ce.push(...M.map(H=>({id:H,message:$e.message})))}let{succeeded:q,message:G}=sn(M,ce,{verb:"update",allFailedMessage:"Couldn't update visibility."});if(G){for(let{id:$e}of ce){let H=F.get($e);H&&ge($e,{visibility:H.visibility,public_url:H.public_url,public_share_id:H.public_share_id})}w(G)}q.length&&(de(),c(new Set),w(`Made ${q.length} clip${q.length===1?"":"s"} ${y}`,{actionLabel:"Undo",onAction:()=>E(q,F,Ce)}))}finally{ie(!1)}}async function E(y,M,B){if(ve.current){w("Wait for visibility changes to finish.");return}ie(!0);try{for(let q of y){let G=M.get(q);G&&ge(q,{visibility:G.visibility,public_url:G.public_url,public_share_id:G.public_share_id})}let F=[],ce=new Map;for(let q of y){let G=M.get(q)?.visibility;G&&(ce.has(G)||ce.set(G,[]),ce.get(G).push(q))}await Promise.all(Array.from(ce,async([q,G])=>{try{let $e=await C("/api/v1/clips/bulk-visibility",{method:"POST",body:{ids:G,visibility:q}});for(let H of $e.clips)ge(H.id,{visibility:H.visibility,public_url:H.public_url,public_share_id:H.public_share_id})}catch($e){F.push(...G.map(H=>({id:H,message:$e.message})))}})),F.length<y.length&&de();let{message:Ce}=sn(y,F,{verb:"undo",allFailedMessage:"Couldn't undo visibility change."});if(Ce){for(let{id:q}of F){let G=B.get(q);G&&ge(q,G)}w(Ce)}}finally{ie(!1)}}async function V(){if(ve.current){w("Wait for visibility changes to finish.");return}let y=Array.from(i),M=oe?.clips||[],B=y.map(Ce=>M.find(q=>q.id===Ce)).filter(Boolean),F=Ar(B,window.location.origin),ce=B.length-F.length;if(!F.length){w("No links to copy \u2014 selected clips are private.");return}try{await navigator.clipboard.writeText(F.join(`
`)),w(`Copied ${F.length} link${F.length===1?"":"s"}`+(ce?` (${ce} skipped, private)`:""))}catch{w("Couldn't copy links to clipboard.")}}async function le(){let y=Array.from(i);_(!1);try{let M=await C("/api/v1/clips/bulk-delete",{method:"POST",body:{ids:y}});c(new Set),de(),w(`Deleted ${M.affected} clip${M.affected===1?"":"s"}.`)}catch(M){w(M.message)}}if(U)return o`<main class="page">
      <${se} name="alert" title="Couldn't load your library" body=${U.message} />
    </main>`;let ye=oe?.clips,Oe=Ir(a),b=!!(a.q||a.game)||Oe>0,R=Lr(ye||[]),z=Number(oe?.total||0),Qe=Number(oe?.total_size_bytes||0),Le=Number(oe?.page||a.page||1),Xe=Le>1||!!oe?.has_more,et=o`<div class="popover-fields">
    <label class="field"><span>Visibility</span>
      <select class="input" value=${a.visibility} onChange=${Y("visibility")}>
        <option value="">Any</option>
        <option value="private">Private</option>
        <option value="public">Public</option>
        <option value="unlisted">Unlisted</option>
      </select>
    </label>
    <label class="field"><span>Status</span>
      <select class="input" value=${a.status} onChange=${Y("status")}>
        <option value="">Any</option>
        <option value="created">Created</option>
        <option value="uploading">Uploading</option>
        <option value="processing">Processing</option>
        <option value="ready">Ready</option>
        <option value="failed">Failed</option>
      </select>
    </label>
    <label class="field"><span>Source</span>
      <input class="input" type="text" value=${a.source_type} onInput=${Y("source_type")} placeholder="Source type" />
    </label>
    <label class="field"><span>From</span>
      <input class="input" type="date" value=${a.from} onInput=${Y("from")} />
    </label>
    <label class="field"><span>To</span>
      <input class="input" type="date" value=${a.to} onInput=${Y("to")} />
    </label>
    <label class="field"><span>Min duration (s)</span>
      <input class="input" type="number" min="0" value=${a.min_duration_seconds} onInput=${Y("min_duration_seconds")} />
    </label>
    <label class="field"><span>Max duration (s)</span>
      <input class="input" type="number" min="0" value=${a.max_duration_seconds} onInput=${Y("max_duration_seconds")} />
    </label>
    <label class="field"><span>Min size (MiB)</span>
      <input class="input" type="number" min="0" step="0.1" value=${a.min_size_mib} onInput=${Y("min_size_mib")} />
    </label>
    <label class="field"><span>Max size (MiB)</span>
      <input class="input" type="number" min="0" step="0.1" value=${a.max_size_mib} onInput=${Y("max_size_mib")} />
    </label>
    <div class="popover-actions">
      <button type="button" class="btn" onClick=${De}>Clear filters</button>
    </div>
  </div>`;return o`<main class="page">
    <div class="lib-header">
      <div>
        <h1>Library</h1>
        <p>${fe?`${z} clip${z===1?"":"s"} \xB7 ${j(Qe)} used`:we?"Totals unavailable":"Loading totals\u2026"}</p>
      </div>
      <div class="seg" role="group" aria-label="View">
        <button type="button" class=${`seg-item ${e==="grid"?"seg-on":""}`}
          aria-pressed=${e==="grid"} onClick=${()=>ae("grid")}>Grid</button>
        <button type="button" class=${`seg-item ${e==="rows"?"seg-on":""}`}
          aria-pressed=${e==="rows"} onClick=${()=>ae("rows")}>Rows</button>
      </div>
    </div>

    <div class="lib-toolbar">
      <input class="input" type="search" aria-label="Search clips" placeholder="Search title or game"
        value=${r} onInput=${ke} />
      <select class="input" aria-label="Sort" value=${a.sort} onChange=${y=>xe(y.target.value)}>
        ${Er.map(([y,M])=>o`<option value=${y}>${M}</option>`)}
      </select>
      <${nn}
        label="Filters"
        panelClass="popover-filters"
        trigger=${({open:y,toggle:M})=>o`<button type="button" class="btn" aria-haspopup="dialog"
          aria-expanded=${y} onClick=${M}>
          ${S("sliders",{size:14})} Filters
          ${Oe>0&&o`<span class="filter-badge">${Oe}</span>`}
        </button>`}
        content=${et} />
    </div>

    ${R.length>0&&o`<div class="lib-chips">
      <button type="button" class=${`chip ${a.game?"":"chip-on"}`} aria-pressed=${!a.game}
        onClick=${()=>pe("")}>All</button>
      ${R.map(y=>o`<button type="button" class=${`chip game-filter-chip ${y.icon_url?"has-icon":""} ${a.game===y.game?"chip-on":""}`}
        aria-label=${`Filter by ${y.label}`} title=${y.label}
        aria-pressed=${a.game===y.game} onClick=${()=>pe(y.game)}>
        ${y.icon_url?o`<img src=${y.icon_url} alt="" loading="lazy" />`:y.label}
      </button>`)}
    </div>`}

    ${ye==null?o`<${zr} />`:ye.length===0?b?o`<${se} name="film" title="No clips match this view"
            body="Try a different search, game, or clear your filters."
            action=${o`<button type="button" class="btn" onClick=${()=>{n(St),s("")}}>Clear filters</button>`} />`:o`<${se} name="upload" title="Connect the Clipline desktop app to start uploading"
            body="New clips uploaded from the desktop app will show up here."
            action=${o`<a class="btn" href="/about">Learn more</a>`} />`:e==="grid"?o`<div class=${`card-grid ${i.size>0?"selecting":""}`}>
          ${ye.map(y=>o`<${He} key=${y.id}
            clip=${{...y,thumbnail_url:jt(y),media_url:$t(y)}}
            href=${`/clip/${encodeURIComponent(y.id)}`}
            selectable selected=${i.has(y.id)} onToggleSelect=${Ie} showVisibility />`)}
        </div>`:o`<${Br} clips=${ye} query=${a} onSort=${xe}
          selected=${i} onToggleSelect=${Ie} />`}

    ${Xe&&o`<nav class="pager" aria-label="Library pages">
      <button type="button" class="btn" disabled=${Le<=1}
        onClick=${()=>Ue(Le-1)}>Previous</button>
      <span>Page ${Le}</span>
      <button type="button" class="btn" disabled=${!oe?.has_more}
        onClick=${()=>Ue(Le+1)}>Next</button>
    </nav>`}

    <${rn} count=${i.size} busy=${p}
      onPublic=${()=>g("public")}
      onPrivate=${()=>g("private")}
      onCopyLinks=${V}
      onDelete=${()=>_(!0)}
      onClear=${()=>c(new Set)} />

    <${be} open=${d}
      title=${`Delete ${i.size} clip${i.size===1?"":"s"}?`}
      body="Public links stop working immediately."
      confirmLabel="Delete" danger
      onConfirm=${le}
      onCancel=${()=>_(!1)} />
  </main>`}function Ct(e,[t,a]){let n=e.sort===t?"ascending":e.sort===a?"descending":"none",r=e.sort===a?t:a;return{ariaSort:n,next:r}}function Br({clips:e,query:t,onSort:a,selected:n,onToggleSelect:r}){let s=Ct(t,wt.title),i=Ct(t,wt.size),c=Ct(t,wt.duration),p=Ct(t,wt.uploaded);return o`<div class="table-wrap"><table class="lib-table clip-rows">
    <thead>
      <tr>
        <th class="row-select-cell"></th>
        <th></th>
        <th aria-sort=${s.ariaSort}><button type="button" class="sort-btn" onClick=${()=>a(s.next)}>Title</button></th>
        <th>Game</th>
        <th>Visibility</th>
        <th aria-sort=${i.ariaSort}><button type="button" class="sort-btn" onClick=${()=>a(i.next)}>Size</button></th>
        <th aria-sort=${c.ariaSort}><button type="button" class="sort-btn" onClick=${()=>a(c.next)}>Duration</button></th>
        <th aria-sort=${p.ariaSort}><button type="button" class="sort-btn" onClick=${()=>a(p.next)}>Uploaded</button></th>
      </tr>
    </thead>
    <tbody>
      ${e.map(u=>o`<tr key=${u.id} class=${n?.has(u.id)?"is-selected":""}>
        <td class="row-select-cell">
          <input class="row-select" type="checkbox" checked=${n?.has(u.id)}
            aria-label=${`Select ${u.title}`} onChange=${()=>r?.(u.id)} />
        </td>
        <td class="row-image"><img class="row-thumb" src=${jt(u)} alt="" width="64" height="36" loading="lazy" /></td>
        <td class="row-title"><a href=${`/clip/${encodeURIComponent(u.id)}`}>${u.title}</a></td>
        <td class="row-game">${u.game_display_name||u.game_name||"\u2014"}</td>
        <td class="row-vis"><span class=${`badge badge-${u.visibility}`}>${u.visibility}</span></td>
        <td class="row-size">${j(u.file_size_bytes)}</td>
        <td class="row-duration">${Re(u.duration_ms)}</td>
        <td class="row-date">${re(u.uploaded_at)}</td>
      </tr>`)}
    </tbody>
  </table></div>`}function zr({count:e=8}){return o`<div class="card-grid">
    ${Array.from({length:e},(t,a)=>o`<div class="clip-card" key=${a}>
      <div class="skeleton-thumb"></div>
      <div class="skeleton-line"></div>
      <div class="skeleton-line is-short"></div>
    </div>`)}
  </div>`}me();function un(e){let t=Number(e);return Number.isFinite(t)&&t>0?t/1e3:0}function dn(e,t){let a=Number.isFinite(e)?e:0,n=t>0?t:Number.MAX_SAFE_INTEGER;return Math.max(0,Math.min(n,a))}function xt(e,t){return t>0?Math.max(0,Math.min(100,e/t*100)):0}function Jt(e){if(!Number.isFinite(e))return"0:00";let t=Math.max(0,Math.round(e)),a=Math.floor(t/60),n=t-a*60;return`${a}:${String(n).padStart(2,"0")}`}function cn(e){if(!Number.isFinite(e))return"0:00.0";let t=Math.max(0,Math.round(e*10)),a=Math.floor(t/600),n=t-a*600,r=Math.floor(n/10);return`${a}:${String(r).padStart(2,"0")}.${n%10}`}function pn(e,t){return`${cn(e)} / ${t>0?cn(t):"0:00.0"}`}function mn(e,t){return(e||[]).map((a,n)=>{let r=Number(a.timestamp_ms);if(!Number.isFinite(r))return null;let s=r/1e3;return s<0||t>0&&s>t?null:{index:n,time:s,label:String(a.label||a.kind||"Marker")}}).filter(Boolean).sort((a,n)=>a.time-n.time)}function fn(e,t){if(!e.length)return null;for(let a of e)if(a.time>t+.05)return a;return e[0]}function _n(e,t){if(!e.length)return null;for(let a=e.length-1;a>=0;a-=1)if(e[a].time<t-.05)return e[a];return e[e.length-1]}var bn="clipline.playerVolume",gn="clipline.clipTheaterMode",Fr=2e3,Or=[.25,.5,.75,1,1.25,1.5,2];function qr(e,t){switch(e){case"Space":case"KeyK":return{kind:"toggle-play"};case"ArrowLeft":return{kind:"seek-by",seconds:t?-1:-5};case"ArrowRight":return{kind:"seek-by",seconds:t?1:5};case"KeyJ":return{kind:"seek-by",seconds:-10};case"KeyL":return{kind:"seek-by",seconds:10};case"Comma":return{kind:"seek-by",seconds:-.1};case"Period":return{kind:"seek-by",seconds:.1};case"KeyM":return{kind:"toggle-mute"};case"Home":return{kind:"seek-to",seconds:0};case"End":return{kind:"seek-to-end"};case"KeyF":case"KeyT":return{kind:"theater"};case"Escape":return{kind:"exit-theater"};default:return null}}function Gr(e){return e instanceof Element?!!e.closest("input, textarea, select, button, a, [contenteditable='true'], [contenteditable='']"):!1}function Vr(){try{let e=window.localStorage.getItem(bn);if(e==null)return 1;let t=Number(e);return Number.isFinite(t)?Math.max(0,Math.min(1,t)):1}catch{return 1}}async function Hr(e,{isCancelled:t,onMuted:a,onError:n}={}){let r=t||(()=>!1);if(!r()){try{await e.play();return}catch{if(r()||!e.paused)return}e.muted=!0,a?.();try{await e.play()}catch(s){r()||n?.(s)}}}function hn(e){try{window.localStorage.setItem(bn,String(Math.max(0,Math.min(1,e))))}catch{}}function Kr(){try{return window.localStorage.getItem(gn)==="true"}catch{return!1}}function jr(e){try{window.localStorage.setItem(gn,String(e))}catch{}}function $n({src:e,poster:t,durationMs:a,markers:n}){let r=N(null),s=N(null),i=N(null),c=N(!1),p=N(!1),u=un(a),[d,_]=h(!1),[l,m]=h(0),[f,$]=h(u),[v,T]=h(0),[x,L]=h(Vr),[W,D]=h(!1),[U,Q]=h(1),[ne,X]=h(!1),[I,te]=h(Kr),[fe,we]=h(!0),[oe,ve]=h(null),[_e,ae]=h(""),de=mn(n,f);function ie(){we(!0),window.clearTimeout(i.current),i.current=window.setTimeout(()=>{let b=r.current;b&&!b.paused&&!b.ended&&!c.current&&we(!1)},Fr)}P(()=>()=>window.clearTimeout(i.current),[]),P(()=>{d||(window.clearTimeout(i.current),we(!0))},[d]),P(()=>{let b=r.current;if(!b)return;let R=()=>Number.isFinite(b.duration)&&b.duration>0?b.duration:u,z=()=>$(R()),Qe=()=>$(R()),Le=()=>{c.current||m(b.currentTime||0)},Xe=()=>{let ce=R();if(!(ce>0)||!b.buffered?.length){T(0);return}let Ce=b.currentTime||0,q=0;for(let G=0;G<b.buffered.length;G+=1){let $e=b.buffered.start(G),H=b.buffered.end(G);if(Ce>=$e&&Ce<=H){q=H;break}q=Math.max(q,H)}T(xt(q,ce))},et=()=>{_(!0),ae(""),ie()},y=()=>_(!1),M=()=>_(!1),B=()=>{L(b.volume),D(b.muted||b.volume===0)},F=()=>ae("Playback unavailable");return b.addEventListener("loadedmetadata",z),b.addEventListener("durationchange",Qe),b.addEventListener("timeupdate",Le),b.addEventListener("progress",Xe),b.addEventListener("play",et),b.addEventListener("pause",y),b.addEventListener("ended",M),b.addEventListener("volumechange",B),b.addEventListener("error",F),()=>{b.removeEventListener("loadedmetadata",z),b.removeEventListener("durationchange",Qe),b.removeEventListener("timeupdate",Le),b.removeEventListener("progress",Xe),b.removeEventListener("play",et),b.removeEventListener("pause",y),b.removeEventListener("ended",M),b.removeEventListener("volumechange",B),b.removeEventListener("error",F)}},[e,u]),P(()=>{r.current&&(r.current.volume=x)},[x]),P(()=>{r.current&&(r.current.muted=W)},[W]),P(()=>{r.current&&(r.current.playbackRate=U)},[U]),P(()=>{let b=r.current;if(!b)return;let R=!1;return Hr(b,{isCancelled:()=>R,onMuted:()=>D(!0),onError:z=>ae(z?.message||"Playback unavailable")}),()=>{R=!0}},[e]),P(()=>{let b=document.documentElement;return b.classList.toggle("clipline-theater",I),()=>b.classList.remove("clipline-theater")},[I]);function ke(b){te(b),jr(b)}function Y(b){let R=r.current;if(!R)return;let z=f>0?dn(b,f):Math.max(0,b);R.currentTime=z,m(z)}function De(b){Y((r.current?.currentTime||0)+b)}async function pe(){let b=r.current;if(b)if(b.paused||b.ended)try{await b.play()}catch(R){ae(R?.message||"Playback failed")}else b.pause()}function xe(){let b=r.current;b&&(b.muted||b.volume===0?(b.muted=!1,b.volume===0&&(b.volume=1,L(1),hn(1)),D(!1)):(b.muted=!0,D(!0)))}function Ue(b){let R=Number(b.target.value);L(R),D(R===0),hn(R);let z=r.current;z&&(z.volume=R,z.muted=R===0)}async function Ie(){try{if(document.fullscreenElement)await document.exitFullscreen();else{let b=s.current,R=r.current;document.fullscreenEnabled&&b?.requestFullscreen?await b.requestFullscreen():R?.webkitEnterFullscreen?R.webkitEnterFullscreen():ae("Fullscreen unavailable")}}catch(b){ae(b?.message||"Fullscreen unavailable")}}function ge(b){let R=r.current?.currentTime||0,z=b>0?fn(de,R):_n(de,R);z&&Y(z.time)}function k(){c.current=!0,p.current=d,d&&r.current?.pause()}function g(b){let R=Number(b.target.value);m(R),Y(R)}function E(){c.current&&(c.current=!1,p.current&&(p.current=!1,r.current?.play().catch(()=>{})))}function V(b){let R=b.currentTarget.getBoundingClientRect();if(!(R.width>0))return;let z=Math.max(0,Math.min(1,(b.clientX-R.left)/R.width));ve({pct:z*100,time:z*(f||0)})}function le(){ve(null)}P(()=>{function b(R){if(R.defaultPrevented||R.ctrlKey||R.metaKey||R.altKey||Gr(R.target))return;let z=qr(R.code,R.shiftKey);if(z&&!(z.kind==="exit-theater"&&!I))switch(R.preventDefault(),ie(),z.kind){case"toggle-play":pe();break;case"seek-by":De(z.seconds);break;case"seek-to":Y(z.seconds);break;case"seek-to-end":Y(f);break;case"toggle-mute":xe();break;case"theater":ke(!I);break;case"exit-theater":ke(!1);break}}return document.addEventListener("keydown",b),()=>document.removeEventListener("keydown",b)},[f,I,d]);function ye(){ne?(X(!1),ie()):!fe&&window.matchMedia("(hover: none)").matches?ie():pe()}function Oe(b){b.pointerType!=="touch"&&ie()}return o`<div class=${`player ${fe||ne?"":"chrome-hidden"}`} ref=${s}
      onPointerMove=${Oe} onPointerEnter=${Oe}
      onPointerLeave=${b=>{b.pointerType!=="touch"&&!r.current?.paused&&we(!1)}}
      onFocusIn=${ie}>
    <video ref=${r} class="player-video" src=${e} poster=${t||void 0}
      preload="metadata" playsinline onClick=${ye}></video>
    ${_e&&o`<div class="player-note">${_e}</div>`}
    <div class="player-overlay" onPointerDown=${ie}>
      <div class="player-timeline" onPointerMove=${V} onPointerLeave=${le}>
        <div class="player-buffered" style=${`width:${v}%`}></div>
        <div class="player-progress" style=${`width:${xt(l,f)}%`}></div>
        ${de.map(b=>o`<span class="player-marker-tick" key=${b.index}
            style=${`left:${xt(b.time,f)}%`} title=${`${b.label} @ ${Jt(b.time)}`}></span>`)}
        <input class="player-scrubber" type="range" min="0" max=${f>0?f:0} step="0.01"
          value=${l} disabled=${!(f>0)} aria-label="Seek"
          onPointerDown=${k} onInput=${g} onChange=${E}
          onPointerUp=${E} onPointerCancel=${E} onLostPointerCapture=${E} />
        ${oe&&o`<div class="player-hover-time" style=${`left:${oe.pct}%`}>${Jt(oe.time)}</div>`}
      </div>
      <div class="player-controls">
        ${de.length>0&&o`<div class="player-cluster">
          <button type="button" class="player-btn" title="Previous marker" aria-label="Previous marker"
            onClick=${()=>ge(-1)}>${S("skipBack",{size:14})}</button>
          <button type="button" class="player-btn" title="Next marker" aria-label="Next marker"
            onClick=${()=>ge(1)}>${S("skipForward",{size:14})}</button>
        </div>`}
        <button type="button" class="player-btn player-play" aria-label=${d?"Pause":"Play"} onClick=${pe}>
          ${S(d?"pause":"play",{size:16})}
        </button>
        <span class="player-time">${pn(l,f)}</span>
        <div class="player-spacer"></div>
        <div class="player-speed-wrap">
          <button type="button" class="player-btn player-speed" aria-label=${`Playback speed: ${U}\xD7`} aria-haspopup="menu" aria-expanded=${ne}
            onClick=${()=>X(b=>!b)}>${U}×</button>
          ${ne&&o`<div class="player-speed-menu" role="menu">
            ${Or.map(b=>o`<button type="button" role="menuitem" key=${b}
                class=${`player-speed-item ${b===U?"is-active":""}`}
                onClick=${()=>{Q(b),X(!1)}}>${b}×</button>`)}
          </div>`}
        </div>
        <button type="button" class="player-btn" aria-label=${W?"Unmute":"Mute"} onClick=${xe}>
          ${S(W?"volumeX":"volume2",{size:14})}
        </button>
        <input class="player-volume" type="range" min="0" max="1" step="0.01" value=${W?0:x}
          aria-label="Volume" onInput=${Ue} />
        <button type="button" class="player-btn" aria-label=${I?"Exit theater mode":"Theater mode"}
          aria-pressed=${I} onClick=${()=>ke(!I)}>${S("theater",{size:14})}</button>
        <button type="button" class="player-btn" aria-label="Fullscreen" onClick=${Ie}>
          ${S("fullscreen",{size:14})}
        </button>
      </div>
    </div>
  </div>`}me();function Wr(e){let t=new Map(e.map(s=>[s.id,s])),a=new Map,n=[],r=0;return e.forEach(s=>{let i=s.parent_comment_id||"";i&&t.has(i)?(a.has(i)||a.set(i,[]),a.get(i).push(s),r+=1):i||(n.push(s),r+=1)}),{roots:n,repliesByParent:a,count:r}}async function Yr({apiClient:e=C,shareId:t,body:a,parentCommentId:n,onReload:r=()=>{},onError:s=w}){let i=a.trim();if(!i)return!1;try{return await e(`/api/v1/public/clips/${encodeURIComponent(t)}/comments`,{method:"POST",body:n?{body:i,parent_comment_id:n}:{body:i}}),r(),!0}catch(c){return s(c.message),!1}}function Zr(e){return(e||"?").trim().slice(0,1).toUpperCase()||"?"}function Jr(e){let t=Kt(e.author_avatar_url);return t?o`<img class="comment-avatar" src=${t} alt="" />`:o`<div class="comment-avatar">${Zr(e.author_name)}</div>`}function vn({shareId:e}){let{user:t}=J(A),[a,n]=h(0),[r,s]=h(""),[i,c]=h(null),[p,u]=h(""),[d,_]=h(null),l=`/api/v1/public/clips/${encodeURIComponent(e)}/comments`,{data:m,error:f}=he(l,a),$=f?[]:m?.comments??null;function v(){n(U=>U+1)}async function T(U,Q){return Yr({shareId:e,body:U,parentCommentId:Q,onReload:v,onError:w})}async function x(U){U.preventDefault(),await T(r)&&s("")}async function L(U,Q){U.preventDefault(),await T(p,Q)&&(u(""),c(null))}async function W(){let U=d;_(null);try{await C(`/api/v1/public/clips/${encodeURIComponent(e)}/comments/${encodeURIComponent(U)}`,{method:"DELETE"}),v()}catch(Q){w(Q.message)}}let D=Wr($||[]);return o`<section class="comments">
    <div class="comments-header"><h2>Comments</h2><span class="muted">${D.count}</span></div>
    ${t?o`<form class="comment-form" onSubmit=${x}>
          <textarea rows="3" maxlength="2000" placeholder="Add a comment" value=${r}
            onInput=${U=>s(U.target.value)}></textarea>
          <div class="comment-form-actions">
            <button type="submit" class="btn btn-primary">${S("message",{size:14})} Post comment</button>
          </div>
        </form>`:o`<p class="comment-signin"><a href="/login">Sign in</a> to comment.</p>`}
    ${$==null?"":D.count===0?o`<p class="comment-signin">No comments yet.</p>`:o`<div class="comment-list">
          ${D.roots.map(U=>yn(U,{depth:0,repliesByParent:D.repliesByParent,user:t,replyOpenId:i,setReplyOpenId:c,replyDraft:p,setReplyDraft:u,submitReply:L,onDelete:_}))}
        </div>`}
    <${be} open=${d!=null} title="Delete this comment?"
      body="This removes the comment from the public clip page." confirmLabel="Delete" danger
      onConfirm=${W} onCancel=${()=>_(null)} />
  </section>`}function yn(e,t){let{depth:a,repliesByParent:n,user:r,replyOpenId:s,setReplyOpenId:i,replyDraft:c,setReplyDraft:p,submitReply:u,onDelete:d}=t,_=n.get(e.id)||[];return o`<article class="comment" key=${e.id}>
    ${Jr(e)}
    <div class="comment-body">
      <div class="comment-head">
        ${e.author_username?o`<a href=${`/u/${encodeURIComponent(e.author_username)}`}>${e.author_name}</a>`:o`<strong>${e.author_name}</strong>`}
        ${e.is_uploader&&o`<span class="comment-badge">Uploader</span>`}
        <span>${gt(e.created_at)}</span>
        <div class="comment-actions">
          ${r&&a===0&&o`<button type="button" class="comment-action"
            onClick=${()=>i(s===e.id?null:e.id)}>
            ${S("message",{size:12})} Reply</button>`}
          ${e.viewer_can_delete&&o`<button type="button" class="comment-delete" aria-label="Delete comment"
            title="Delete comment" onClick=${()=>d(e.id)}>${S("trash",{size:12})}</button>`}
        </div>
      </div>
      <p class="comment-text">${e.body}</p>
      ${r&&a===0&&s===e.id&&o`<form class="comment-reply-form"
        onSubmit=${l=>u(l,e.id)}>
        <textarea rows="2" maxlength="2000" placeholder="Write a reply" value=${c}
          onInput=${l=>p(l.target.value)}></textarea>
        <div class="comment-form-actions">
          <button type="submit" class="btn btn-primary">${S("message",{size:14})} Post reply</button>
        </div>
      </form>`}
      ${_.length>0&&o`<div class="comment-replies">
        ${_.map(l=>yn(l,{...t,depth:a+1}))}
      </div>`}
    </div>
  </article>`}var Qr=["private","public","unlisted"];function Xr(e,t){return e==="clip"?!0:!!t?.viewer_can_edit}function es(e,t,a){return e==="public"?t.shareId:a?.public_share_id||null}function ts(e,t,a){return e==="clip"?t.clipId:a?.viewer_clip_id||null}function as(e){let t=e?.height!=null?e.height:"",a=Math.round(e?.fps||0)||"";return`${t}p${a}`}function ns(e,t=8){let a=new URLSearchParams;return e&&a.set("share_id",e),a.set("limit",String(t)),`/api/v1/public/recommendations?${a}`}function rs(e,t,a=8){return(e||[]).filter(n=>n.share_id!==t).slice(0,a)}function ss(e,t,a){let n=e==="clip"?a||{}:{display_name:t?.author_name||null,username:t?.author_username||null,avatar_url:t?.author_avatar_url||null},r=n.username||null;return{label:n.display_name||r||"Unknown creator",username:r,href:r?`/u/${encodeURIComponent(r)}`:null,avatarUser:n}}function os({author:e}){let t=o`
    <${Ne} user=${e.avatarUser} size=${36} />
    <span class="watch-author-name">${e.label}</span>
  `,a=e.href?o`<a class="watch-author-link" href=${e.href}>${t}</a>`:o`<span class="watch-author-link watch-author-static">${t}</span>`;return o`<div class="watch-author-row">${a}</div>`}function Qt({route:e}){let{user:t,ready:a}=J(A),[n,r]=h(null),[s,i]=h(null),[c,p]=h([]),[u,d]=h(!1),[_,l]=h(""),[m,f]=h(!1),[$,v]=h(""),[T,x]=h(!1),[L,W]=h(!1),[D,U]=h(!1),Q=e.name==="clip"?`clip:${e.clipId}`:`public:${e.shareId}`,ne=es(e.name,e,n),X=e.name==="public"||!!n;if(P(()=>{let k=new AbortController;r(null),i(null),d(!1),f(!1),U(!1),x(!1);let g=e.name==="clip"?`/api/v1/clips/${encodeURIComponent(e.clipId)}`:`/api/v1/public/clips/${encodeURIComponent(e.shareId)}`;return C(g,{signal:k.signal}).then(E=>{r(E),e.name==="public"&&C(`/api/v1/public/clips/${encodeURIComponent(e.shareId)}/view`,{method:"POST",body:{},signal:k.signal}).then(V=>r(le=>le&&{...le,view_count:V.view_count})).catch(()=>{})}).catch(E=>{E?.name!=="AbortError"&&i(E)}),()=>k.abort()},[Q]),P(()=>{if(!X){p([]);return}let k=new AbortController;return p([]),C(ns(ne,8),{signal:k.signal}).then(g=>p(g.clips||[])).catch(()=>{}),()=>k.abort()},[Q,ne,X]),s)return o`<main class="page"><${se} name="alert" title="Couldn't load this clip" body=${s.message} /></main>`;if(!n)return o`<main class="page watch"><div><div class="skeleton-thumb"></div></div><aside class="upnext"></aside></main>`;let I=a&&!!t&&Xr(e.name,n),te=ne,fe=ts(e.name,e,n),we=e.name==="clip"?$t({id:n.id}):Ve({share_id:e.shareId}),oe=e.name==="clip"?Za({id:n.id}):vt({share_id:e.shareId}),ve=ss(e.name,n,t),_e=n.public_url??n.share_url??null,ae=Ze(_e,window.location.origin,te),de=e.name==="clip";function ie(){l(n.title),d(!0)}async function ke(k){k?.preventDefault?.();let g=_.trim();if(!g||g===n.title){d(!1);return}try{await C(`/api/v1/clips/${encodeURIComponent(fe)}`,{method:"PATCH",body:{title:g}}),r(E=>({...E,title:g})),d(!1),w("Title saved.")}catch(E){w(E.message)}}function Y(){v(n.description||""),f(!0)}async function De(){let k=$.trim();try{await C(`/api/v1/clips/${encodeURIComponent(fe)}`,{method:"PATCH",body:{description:k||null}}),r(g=>({...g,description:k||null})),f(!1),w("Description saved.")}catch(g){w(g.message)}}async function pe(k,{force:g=!1}={}){let E=n.visibility;if(!(E===k&&!g)){r(V=>({...V,visibility:k}));try{let V=await C(`/api/v1/clips/${encodeURIComponent(fe)}/visibility`,{method:"POST",body:{visibility:k}});r(le=>({...le,visibility:V.visibility,public_url:V.public_url,public_share_id:V.public_share_id})),w(`Visibility set to ${k}.`,{actionLabel:"Undo",onAction:()=>pe(E,{force:!0})})}catch(V){r(le=>({...le,visibility:E})),w(V.message)}}}async function xe(){if(ae)try{await navigator.clipboard.writeText(ae),w("Link copied.")}catch{w("Couldn't copy the link.")}}async function Ue(){W(!1);try{await C(`/api/v1/clips/${encodeURIComponent(fe)}`,{method:"DELETE"}),w("Clip deleted."),K("/library")}catch(k){w(k.message)}}let Ie=[n.game_name&&o`<a class="chip chip-on" href=${`/game/${encodeURIComponent(n.game_category_id||n.game_name)}`}>${n.game_display_name||n.game_name}</a>`,Fe(n.view_count),`Recorded ${re(n.recorded_at)}`].filter(Boolean),ge=rs(c,te,8);return o`<main class="page watch">
    <div>
      <${$n} src=${we} poster=${oe} durationMs=${n.duration_ms} markers=${n.markers} />
      <div class=${`watch-heading ${n.game_video_art_url?"has-game-art":""}`}>
        ${n.game_video_art_url&&o`<img class="watch-game-art" src=${n.game_video_art_url} alt="" />`}
        <div class="watch-heading-content">
        <div class="watch-titlerow">
          ${u?o`<input class="input watch-title-input" value=${_} autofocus
                onInput=${k=>l(k.target.value)} onBlur=${ke}
                onKeyDown=${k=>{k.key==="Enter"&&ke(k),k.key==="Escape"&&d(!1)}} />`:o`<h1>${n.title}
                ${I&&o`<button type="button" class="edit-pencil" aria-label="Edit title" onClick=${ie}
                  >${S("edit",{size:14})}</button>`}</h1>`}
        </div>
        <${os} author=${ve} />
        <p class="watch-meta">${Ie.map((k,g)=>o`${g>0?" \xB7 ":""}${k}`)}</p>
        </div>
      </div>

      ${I&&o`<div class="watch-actions">
        <div class="seg" role="radiogroup" aria-label="Visibility">
          ${Qr.map(k=>o`<button type="button" role="radio" key=${k} aria-checked=${n.visibility===k}
              class=${`seg-item ${n.visibility===k?"seg-on":""}`} onClick=${()=>pe(k)}
              >${k[0].toUpperCase()+k.slice(1)}</button>`)}
        </div>
        <button type="button" class="btn btn-primary" disabled=${!ae} onClick=${xe}>
          ${S("copy",{size:14})} Copy share link</button>
        <div class="watch-more">
          <button type="button" class="btn" aria-label="More clip actions" aria-haspopup="menu" aria-expanded=${T}
            onClick=${()=>x(k=>!k)}>⋯</button>
          ${T&&o`<div class="menu" role="menu">
            <button type="button" class="menu-danger" role="menuitem"
              onClick=${()=>{x(!1),W(!0)}}>${S("trash",{size:14})} Delete clip</button>
          </div>`}
        </div>
      </div>`}

      <div class="watch-desc">
        ${m?o`<textarea class="input" rows="5" value=${$} autofocus
              onInput=${k=>v(k.target.value)} onBlur=${De}
              onKeyDown=${k=>{k.key==="Enter"&&(k.ctrlKey||k.metaKey)&&De(),k.key==="Escape"&&f(!1)}}></textarea>`:n.description?o`<p>${n.description}
              ${I&&o`<button type="button" class="edit-pencil" aria-label="Edit description" onClick=${Y}
                >${S("edit",{size:12})}</button>`}</p>`:I?o`<button type="button" class="watch-desc-add" onClick=${Y}>+ Add a description</button>`:""}
      </div>

      ${de&&o`<button type="button" class="details-strip" aria-expanded=${D}
        onClick=${()=>U(k=>!k)}>
        <span><b>${Re(n.duration_ms)}</b> length</span>
        <span><b>${j(n.file_size_bytes)}</b></span>
        <span><b>${as(n)}</b></span>
        <span><b>${n.video_codec}/${n.audio_codec}</b> ${n.container}</span>
        <span class="details-chev">${D?"\u25B4 less":"\u25BE more"}</span>
      </button>`}
      ${de&&D&&o`<dl class="details-full">
        <div><dt>Recorded</dt><dd>${re(n.recorded_at)}</dd></div>
        <div><dt>Uploaded</dt><dd>${re(n.uploaded_at)}</dd></div>
        <div><dt>Dimensions</dt><dd>${n.width&&n.height?`${n.width} x ${n.height}`:"Unknown"}</dd></div>
        <div><dt>FPS</dt><dd>${n.fps??"Unknown"}</dd></div>
        <div><dt>Container</dt><dd>${n.container||"Unknown"}</dd></div>
        <div><dt>Video codec</dt><dd>${n.video_codec||"Unknown"}</dd></div>
        <div><dt>Audio codec</dt><dd>${n.audio_codec||"Unknown"}</dd></div>
        <div><dt>Source</dt><dd>${n.source_type||"Unknown"}</dd></div>
        <div><dt>Checksum</dt><dd>${n.checksum_sha256||"Unknown"}</dd></div>
      </dl>`}

      ${te&&o`<${vn} shareId=${te} />`}
    </div>
    <aside class="upnext">
      <h4 class="kicker">Up next</h4>
      ${ge.map(k=>o`<a class="upnext-row" key=${k.share_id} href=${`/c/${encodeURIComponent(k.share_id)}`}>
          <img src=${Ee(k)} alt="" loading="lazy" />
          <span><b>${k.title}</b><small>${k.author_name} · ${k.game_display_name||k.game_name||"No game"} · ${Fe(k.view_count)}</small></span>
        </a>`)}
    </aside>

    <${be} open=${L} title="Delete this clip?" body="Public links stop working immediately."
      confirmLabel="Delete" danger onConfirm=${Ue} onCancel=${()=>W(!1)} />
  </main>`}me();var Xt=[{top:"4%",left:"4%",width:"34%",rotate:-7},{top:"0%",left:"44%",width:"30%",rotate:5},{top:"34%",left:"68%",width:"28%",rotate:-4},{top:"50%",left:"8%",width:"30%",rotate:6},{top:"62%",left:"42%",width:"26%",rotate:-5},{top:"26%",left:"-4%",width:"22%",rotate:9}];function is(e){return Array.isArray(e)?e.slice(0,Xt.length).map((t,a)=>({clip:t,...Xt[a]})):[]}function ls(e){let t=e?.clips;if(!Array.isArray(t)||t.length===0)return null;let a=t.length,n=e.has_more?"+":"";return`${a}${n} clip${a===1?"":"s"} on this instance`}function cs({top:e,left:t,width:a,rotate:n}){return`top:${e};left:${t};width:${a};transform:rotate(${n}deg);`}function wn(e){let t=String(e||"").trim();return t||null}function us(){let{data:e}=he(`/api/v1/public/clips?page_size=${Xt.length}`),t=is(e?.clips),a=ls(e);return o`<aside class="login-montage" aria-hidden="true">
    ${t.length>0&&o`<div class="login-montage-tiles">
      ${t.map((n,r)=>o`<img key=${r} class="login-montage-tile" style=${cs(n)}
        src=${Ee(n.clip)} alt="" loading="lazy" />`)}
    </div>`}
    <div class="login-montage-copy">
      <h2>Your clips. Your server.</h2>
      ${a&&o`<p>${a}</p>`}
    </div>
  </aside>`}function Tt({titleId:e,children:t}){return o`<div class="login-page">
    <${us} />
    <section class="login-panel" aria-labelledby=${e}>
      <div class="login-brand" aria-hidden="true">
        <img src="/clipline-icon.svg" alt="" width="32" height="32" />
        <span class="login-brand-word">CLIP<span class="wordmark-accent">LINE</span></span>
        <span class="login-brand-descriptor">CLOUD</span>
      </div>
      ${t}
    </section>
  </div>`}function ds(e){if(typeof e!="string"||!e.startsWith("/")||e.startsWith("//")||e.includes("\\"))return"/library";let t=new URL(e,"https://clipline.invalid");return t.origin!=="https://clipline.invalid"||t.pathname==="/login"?"/library":t.pathname+t.search+t.hash}function kn({route:e={}}){let t=ds(e.returnTo),{user:a}=J(A),[n,r]=h(""),[s,i]=h(""),[c,p]=h(""),[u,d]=h(!1);if(P(()=>{a&&K(a.password_change_required?"/account":t)},[a]),a)return null;async function _(l){if(l.preventDefault(),!u){d(!0),p("");try{let m=await C("/api/v1/auth/login",{method:"POST",body:{username:n,password:s}});Se(m.csrf_token),A.set({user:m.user,csrfToken:m.csrf_token,ready:!0}),K(m.user.password_change_required?"/account":t)}catch(m){p(m instanceof Me?m.message:"Sign in failed"),d(!1)}}}return o`<${Tt} titleId="login-title">
    <h1 id="login-title">Sign in</h1>
    ${c&&o`<p class="form-error" role="alert">${c}</p>`}
    <form class="login-form" onSubmit=${_}>
      <label class="login-field">
        <span>Username</span>
        <input class="input" name="username" autocomplete="username" required
          value=${n} onInput=${l=>r(l.target.value)} />
      </label>
      <label class="login-field">
        <span>Password</span>
        <input class="input" name="password" type="password" autocomplete="current-password" required
          value=${s} onInput=${l=>i(l.target.value)} />
      </label>
      <button class="btn btn-primary" type="submit" disabled=${u}>${u?"Signing in\u2026":"Sign in"}</button>
    </form>
    <p class="login-hint">Accounts are created by this server's admin.</p>
  </${Tt}>`}function Cn({route:e}){let t=!!e.invite,a=e.token?"form":"missing-token",[n,r]=h(""),[s,i]=h(!1),c=t;async function p(_){if(_.preventDefault(),s)return;i(!0),r("");let l=new FormData(_.currentTarget),m={reset_token:e.token,new_password:String(l.get("new_password")||"")};c&&(m.username=String(l.get("username")||""),m.display_name=wn(l.get("display_name")),m.email=wn(l.get("email")));try{await C("/api/v1/auth/reset-password",{method:"POST",body:m}),w(c?"Account created. Sign in with your new password.":"Password set. Sign in with your new password."),K("/login")}catch(f){r(f instanceof Me?f.message:"Request failed"),i(!1)}}return o`<${Tt} titleId="reset-title">
    <h1 id="reset-title">${c?"Create account":"Set password"}</h1>
    <p class="login-copy">${c?"Choose your Clipline Cloud account details.":"Choose a new password for your Clipline Cloud account."}</p>
    ${a==="missing-token"?o`<p class="form-error" role="alert">This reset link is missing a token.</p>`:o`
        ${n&&o`<p class="form-error" role="alert">${n}</p>`}
        <form class="login-form" onSubmit=${p}>
          ${c&&o`
            <label class="login-field">
              <span>Username</span>
              <input class="input" name="username" autocomplete="username" required />
            </label>
            <label class="login-field">
              <span>Display name</span>
              <input class="input" name="display_name" autocomplete="name" />
            </label>
            <label class="login-field">
              <span>Email</span>
              <input class="input" name="email" type="email" autocomplete="email" />
            </label>
          `}
          <label class="login-field">
            <span>New password</span>
            <input class="input" name="new_password" type="password" autocomplete="new-password" minlength="8" required />
          </label>
          <button class="btn btn-primary" type="submit" disabled=${s}>
            ${s?c?"Creating account\u2026":"Setting password\u2026":c?"Create account":"Set password"}
          </button>
        </form>
      `}
    ${!c&&o`<a class="btn" href="/login">Sign in</a>`}
  </${Tt}>`}me();function Je({label:e,value:t,sub:a,meter:n,tone:r}){let s=r?` stat-${r}`:"";return o`<div class="stat-card">
    <p class="stat-label">${e}</p>
    <p class=${`stat-value${s}`}>${t}</p>
    ${a!=null&&o`<p class="stat-sub">${a}</p>`}
    ${n!=null&&o`<div class="stat-meter${s}">
      <span style=${`width:${Math.max(0,Math.min(1,n))*100}%`}></span>
    </div>`}
  </div>`}function ps(e){let t=Number(e?.global_storage_warning_threshold_bytes||0);if(!t)return null;let a=Number(e?.total_storage_bytes||0);return Math.max(0,Math.min(1,a/t))}function ms(e){if(!e?.global_storage_warning_threshold_bytes)return"Disabled";let t=j(e.global_storage_warning_threshold_bytes);return e.global_storage_warning?`At or above ${t}`:`Below ${t}`}function fs({deadJobs:e=[],failedUploads:t=[]}={}){let a=e.length+t.length;return{failedCount:a,healthy:a===0}}function ue(e,t){return o`<div><dt>${e}</dt><dd>${t??"Unknown"}</dd></div>`}function Sn({overview:e,deadJobs:t,failedUploads:a}){let n=ps(e),{failedCount:r,healthy:s}=fs({deadJobs:t,failedUploads:a}),i=e.global_storage_warning_threshold_bytes;return o`<div>
    <div class="stat-grid">
      <${Je} label="Clips" value=${String(e.total_clips)} />
      <${Je} label="Storage" value=${j(e.total_storage_bytes)}
        sub=${i?`${j(i)} warning threshold`:null}
        meter=${n} tone=${e.global_storage_warning?"danger":void 0} />
      <${Je} label="Users" value=${String(e.total_users)} />
      <${Je} label="Jobs" value=${s?"All healthy":String(r)}
        tone=${s?"success":"danger"} />
    </div>
    <div class="panel">
      <h2>Server summary</h2>
      <dl class="ad-kv">
        ${ue("Server version",e.server_version)}
        ${ue("API version",e.api_version)}
        ${ue("Public URL",e.public_url)}
        ${e.additional_public_urls?.length?ue("Additional public URLs",e.additional_public_urls.join(", ")):null}
        ${ue("Database",e.database_backend)}
        ${ue("Storage",`${e.storage_backend} \u2014 ${e.storage_summary}`)}
        ${ue("Stored clips",`${e.total_clips} clips \u2014 ${j(e.total_storage_bytes)}`)}
        ${ue("Users",`${e.total_users} total`)}
        ${ue("Max upload",j(e.max_upload_size_bytes))}
        ${ue("Part size",j(e.upload_part_size_bytes))}
        ${ue("Single PUT max",j(e.single_put_max_bytes))}
        ${ue("Active uploads/user",e.max_active_upload_sessions_per_user)}
        ${ue("User quota",e.user_storage_quota_bytes?j(e.user_storage_quota_bytes):"Disabled")}
        ${ue("Storage warning",ms(e))}
        ${ue("Upload TTL",`${e.upload_session_ttl_seconds}s`)}
        ${ue("Direct S3 uploads",e.direct_s3_uploads?"Enabled":"Disabled")}
        ${ue("Public media",`${e.public_media_mode}, ${e.public_read_url_ttl_seconds}s TTL`)}
      </dl>
    </div>
  </div>`}me();function Pt(e){let t=String(e||"").trim();return t||null}function _s(e,t){return!(e.is_disabled||t?.id===e.id||e.role==="owner"||e.role==="admin"&&t?.role!=="owner")}function hs(e,t){return!(!e.is_disabled||t?.id===e.id||e.role==="owner"||e.role==="admin"&&t?.role!=="owner")}function bs(e,t){return t?.role==="owner"&&e.role!=="owner"&&t?.id!==e.id}function gs(e,t){return!(t?.id===e.id||e.role==="owner"||e.role==="admin"&&t?.role!=="owner")}function $s(e,t){return t?.role==="owner"||!["admin","owner"].includes(e.role)}function ea(e){return e?[["user","User"],["admin","Admin"]]:[["user","User"]]}function vs({isOwner:e,onCreated:t}){let[a,n]=h(!1);async function r(s){if(s.preventDefault(),a)return;n(!0);let i=s.currentTarget,c=new FormData(i);try{await C("/api/v1/users",{method:"POST",body:{username:String(c.get("username")||""),display_name:Pt(c.get("display_name")),email:Pt(c.get("email")),password:Pt(c.get("password")),reauth_password:String(c.get("reauth_password")||""),role:String(c.get("role")||"user")}}),w("User created."),i.reset(),t()}catch(p){w(p.message)}finally{n(!1)}}return o`<form class="panel section" onSubmit=${r}>
    <h2>Create user</h2>
    <label class="field"><span>Username</span><input class="input" name="username" required /></label>
    <label class="field"><span>Display name</span><input class="input" name="display_name" placeholder="Optional" /></label>
    <label class="field"><span>Email</span><input class="input" name="email" type="email" placeholder="Optional" /></label>
    <label class="field"><span>Password</span><input class="input" name="password" type="password" required /></label>
    <label class="field"><span>Role</span>
      <select class="input" name="role">
        ${ea(e).map(([s,i])=>o`<option value=${s}>${i}</option>`)}
      </select>
    </label>
    <label class="field"><span>Your password</span><input class="input" name="reauth_password" type="password" autocomplete="current-password" required /></label>
    <button class="btn btn-primary" type="submit" disabled=${a}>${S("plus",{size:14})} Create user</button>
  </form>`}function ys({isOwner:e,smtpEnabled:t,onCreated:a}){let[n,r]=h(!1);async function s(i){if(i.preventDefault(),n)return;r(!0);let c=new FormData(i.currentTarget),p=i.submitter?.value==="email"?"email":"link";try{let u=await C("/api/v1/invites",{method:"POST",body:{role:String(c.get("role")||"user"),email:Pt(c.get("email")),send_email:p==="email",reauth_password:String(c.get("reauth_password")||"")}});w(p==="email"?"Invite sent.":"Invite link created."),a({...u,kind:"invite"})}catch(u){w(u.message)}finally{r(!1)}}return o`<form class="panel section" onSubmit=${s}>
    <h2>Invite link</h2>
    <label class="field"><span>Role</span>
      <select class="input" name="role">
        ${ea(e).map(([i,c])=>o`<option value=${i}>${c}</option>`)}
      </select>
    </label>
    <label class="field"><span>Email</span>
      <input class="input" name="email" type="email" placeholder=${t?"Optional":"SMTP disabled"} disabled=${!t} />
    </label>
    <label class="field"><span>Your password</span><input class="input" name="reauth_password" type="password" autocomplete="current-password" required /></label>
    <div class="actions">
      <button class="btn" type="submit" name="intent" value="link" disabled=${n}>${S("copy",{size:14})} Generate link</button>
      ${t&&o`<button class="btn btn-primary" type="submit" name="intent" value="email" disabled=${n}>${S("message",{size:14})} Send email</button>`}
    </div>
  </form>`}function ws({resetLink:e}){if(!e)return null;let t=e.kind==="invite"?"Invite":"Reset",a=e.username?` for ${e.username}`:"",n=async()=>{try{await navigator.clipboard.writeText(e.reset_url),w("Copied to clipboard.")}catch{w("Copy failed. Select and copy the URL manually.")}};return o`<div class="notice admin-reset-link">
    <div>
      <strong>${t} link created${a}</strong>
      <span>Expires ${re(e.expires_at)}</span>
      <code>${e.reset_url}</code>
    </div>
    <button class="btn" type="button" onClick=${n}>${S("copy",{size:14})} Copy</button>
  </div>`}function ks(e){return e.is_disabled?o`<span class="badge badge-warn">Disabled</span>`:o`<span class="badge badge-public">Active</span>`}function Cs(e){return e?e.user_storage_quota_bytes!=null&&e.user_storage_quota_bytes>0?e.user_storage_quota_bytes:e.user_storage_quota_env_fallback_bytes??null:null}function Ss(e,t){if(e.storage_quota_bytes!=null&&e.storage_quota_bytes>0)return j(e.storage_quota_bytes);let a=Cs(t);return a!=null&&a>0?`Default (${j(a)})`:"No limit"}function xs({user:e,currentUser:t,settings:a,onQuota:n,onReset:r,onDisable:s,onEnable:i,onRole:c,onPurge:p}){let u=Ss(e,a),d=!_s(e,t),_=!hs(e,t),l=!gs(e,t),m=bs(e,t),[f,$]=h(e.role);return P(()=>{$(e.role)},[e.role]),o`<tr>
    <td>
      <strong>${e.username}</strong>
      <div class="muted">${e.display_name||e.id}</div>
      ${e.email&&o`<div class="muted">${e.email}</div>`}
    </td>
    <td data-label="Role">
      ${m?o`<select class="input input-compact" aria-label=${`Role for ${e.username}`} value=${f}
            onChange=${v=>{let T=v.target.value;T!==e.role&&($(e.role),c(e,T))}}>
            ${ea(!0).map(([v,T])=>o`<option value=${v} selected=${f===v}>${T}</option>`)}
          </select>`:e.role}
    </td>
    <td data-label="Status">${ks(e)}</td>
    <td data-label="Storage">
      <div><strong>${j(e.storage_bytes||0)}</strong>
        <div class="muted">quota ${u}</div></div>
    </td>
    <td data-label="Last login">${re(e.last_login_at)}</td>
    <td>
      <div class="actions">
        <button class="btn" type="button" onClick=${()=>n(e)}>${S("sliders",{size:14})} Quota</button>
        <button class="btn" type="button" disabled=${!$s(e,t)} onClick=${()=>r(e)}>${S("clipboard",{size:14})} Reset link</button>
        ${e.is_disabled?o`<button class="btn" type="button" disabled=${_} onClick=${()=>i(e)}>${S("check",{size:14})} Enable</button>`:o`<button class="btn btn-danger" type="button" disabled=${d} onClick=${()=>s(e)}>${S("x",{size:14})} Disable</button>`}
        <button class="btn btn-danger" type="button" disabled=${l} onClick=${()=>p(e)}>${S("trash",{size:14})} Delete</button>
      </div>
    </td>
  </tr>`}function xn({users:e,settings:t,currentUser:a,resetLink:n,setResetLink:r,reload:s}){let[i,c]=h(null),p=a?.role==="owner",u=!!t?.smtp_enabled,d=()=>c(null);async function _(){let{type:m,user:f,value:$}=i;d();try{if(m==="quota"){let v=$.trim()?ta($):null;await C(`/api/v1/users/${encodeURIComponent(f.id)}`,{method:"PATCH",body:{storage_quota_bytes:v}}),w("Storage quota updated.")}else if(m==="disable")await C(`/api/v1/users/${encodeURIComponent(f.id)}`,{method:"DELETE",body:{reauth_password:$}}),w("User disabled.");else if(m==="enable")await C(`/api/v1/users/${encodeURIComponent(f.id)}`,{method:"PATCH",body:{is_disabled:!1,reauth_password:$}}),w("User enabled.");else if(m==="role")await C(`/api/v1/users/${encodeURIComponent(f.id)}`,{method:"PATCH",body:{role:$.role,reauth_password:$.password}}),w(`Role updated to ${$.role}.`);else if(m==="purge")await C(`/api/v1/users/${encodeURIComponent(f.id)}/purge`,{method:"POST",body:{reauth_password:$}}),w("User deleted.");else if(m==="reset"){let v=await C(`/api/v1/users/${encodeURIComponent(f.id)}/reset-password`,{method:"POST",body:{reauth_password:$}});r({...v,username:f.username,kind:"reset"}),w("Reset link created.")}s()}catch(v){w(v.message),s()}}let l={quota:{title:"Set storage quota",description:"Enter a per-user storage limit in GiB. Leave it blank to remove the per-user limit.",confirmLabel:"Save quota",danger:!1,field:o`<label class="field"><span>Quota GiB</span>
        <input class="input" type="number" min="0" step="0.1" placeholder="No per-user limit"
          value=${i?.value||""} onInput=${m=>c(f=>({...f,value:m.target.value}))} /></label>`},disable:{title:"Disable user?",description:"This immediately revokes the user's sessions and device tokens.",confirmLabel:"Disable",danger:!0,field:o`<label class="field"><span>Your password</span>
        <input class="input" type="password" required value=${i?.value||""}
          onInput=${m=>c(f=>({...f,value:m.target.value}))} /></label>`},enable:{title:"Enable user?",description:"This restores sign-in access for the selected account.",confirmLabel:"Enable",danger:!1,field:o`<label class="field"><span>Your password</span>
        <input class="input" type="password" required value=${i?.value||""}
          onInput=${m=>c(f=>({...f,value:m.target.value}))} /></label>`},role:{title:"Change user role?",description:`Set ${i?.user?.username||"this user"} to ${i?.value?.role||"the selected role"}.`,confirmLabel:"Save role",danger:!1,field:o`<label class="field"><span>Your password</span>
        <input class="input" type="password" required value=${i?.value?.password||""}
          onInput=${m=>c(f=>({...f,value:{...f.value,password:m.target.value}}))} /></label>`},purge:{title:"Delete user permanently?",description:"This removes the account, clips, comments, and auth records. This cannot be undone.",confirmLabel:"Delete user",danger:!0,field:o`<label class="field"><span>Your password</span>
        <input class="input" type="password" required value=${i?.value||""}
          onInput=${m=>c(f=>({...f,value:m.target.value}))} /></label>`},reset:{title:"Create reset link?",description:"This creates a temporary password reset link for the selected user.",confirmLabel:"Create link",danger:!1,field:o`<label class="field"><span>Your password</span>
        <input class="input" type="password" required value=${i?.value||""}
          onInput=${m=>c(f=>({...f,value:m.target.value}))} /></label>`}}[i?.type];return o`<div class="admin-users-layout">
    <div class="admin-users-forms">
      <${vs} isOwner=${p} onCreated=${()=>{r(null),s()}} />
      <${ys} isOwner=${p} smtpEnabled=${u}
        onCreated=${m=>{r(m),s()}} />
    </div>
    <div class="panel admin-users-table">
      <div class="section-header">
        <h2>Users</h2>
        <span class="muted">${e.length} total</span>
      </div>
      <${ws} resetLink=${n} />
      <div class="table-wrap">
        <table class="lib-table">
          <thead><tr><th>Username</th><th>Role</th><th>Status</th><th>Storage</th><th>Last login</th><th></th></tr></thead>
          <tbody>
            ${e.map(m=>o`<${xs} key=${m.id} user=${m} currentUser=${a} settings=${t}
              onQuota=${f=>c({type:"quota",user:f,value:""})}
              onReset=${f=>c({type:"reset",user:f,value:""})}
              onDisable=${f=>c({type:"disable",user:f,value:""})}
              onEnable=${f=>c({type:"enable",user:f,value:""})}
              onRole=${(f,$)=>c({type:"role",user:f,value:{role:$,password:""}})}
              onPurge=${f=>c({type:"purge",user:f,value:""})} />`)}
          </tbody>
        </table>
      </div>
    </div>
    <${be} open=${!!i}
      title=${l?.title}
      body=${l&&o`${l.description} ${l.field}`}
      confirmLabel=${l?.confirmLabel} danger=${l?.danger}
      confirmDisabled=${i?.type==="quota"?!1:i?.type==="role"?!i?.value?.password?.trim():!i?.value?.trim()}
      onConfirm=${_} onCancel=${d} />
  </div>`}function ta(e){let t=Number(String(e||"").trim());if(!Number.isFinite(t)||t<0)throw new Error("Storage quota must be a non-negative number");return Math.round(t*1024*1024*1024)}me();function Mt(e){let t=String(e||"").trim();return t||null}function Tn(e){return e==null||e<=0?"":String(Math.round(e/1024**3*100)/100)}function Pn({settings:e,isOwner:t,reload:a}){let[n,r]=h(!1),[s,i]=h(!1);async function c(p){if(p.preventDefault(),!n){r(!0);try{let u=new FormData(p.currentTarget),d={allow_vod_uploads:u.get("allow_vod_uploads")==="on",vod_threshold_minutes:Number(u.get("vod_threshold_minutes")||30)};if(s){let _=String(u.get("user_storage_quota_gib")||"").trim();d.user_storage_quota_bytes=_?ta(_):null}if(t){d.about_text=String(u.get("about_text")||""),d.smtp_enabled=u.get("smtp_enabled")==="on",d.smtp_host=Mt(u.get("smtp_host")),d.smtp_port=Number(u.get("smtp_port")||587),d.smtp_tls_mode=String(u.get("smtp_tls_mode")||"starttls"),d.smtp_username=Mt(u.get("smtp_username")),d.smtp_from_email=Mt(u.get("smtp_from_email")),d.smtp_from_name=Mt(u.get("smtp_from_name"));let _=String(u.get("smtp_password")||"").trim();_&&(d.smtp_password=_),u.get("smtp_password_clear")==="on"&&(d.smtp_password_clear=!0)}await C("/api/v1/admin/settings",{method:"PATCH",body:d}),w("Settings saved."),i(!1),a()}catch(u){w(u.message)}finally{r(!1)}}}return o`<form class="admin-settings-page" onSubmit=${c}>
    <section class="settings-section">
      <div class="settings-copy">
        <h2>Upload policy</h2>
        <p>Control whether long recordings can be uploaded and where Clipline classifies a clip as a full VOD.</p>
      </div>
      <div class="settings-controls">
        <label class="check-field">
          <input name="allow_vod_uploads" type="checkbox" checked=${e.allow_vod_uploads} />
          <span>Allow full-length VOD uploads</span>
        </label>
        <label class="field"><span>VOD threshold minutes</span>
          <input class="input" name="vod_threshold_minutes" type="number" min="0" value=${e.vod_threshold_minutes??30} /></label>
      </div>
    </section>

    <section class="settings-section">
      <div class="settings-copy">
        <h2>Default storage quota</h2>
        <p>Per-user storage limit for accounts without an individual quota. Leave blank and save to use the environment default when set. Enter 0 to disable quotas. Leave unchanged to keep the current stored value.</p>
      </div>
      <div class="settings-controls">
        <label class="field"><span>Default quota GiB</span>
          <input class="input" name="user_storage_quota_gib" type="number" min="0" step="0.1"
            placeholder=${e.user_storage_quota_env_fallback_bytes?`Env default: ${Tn(e.user_storage_quota_env_fallback_bytes)} GiB`:"No default quota"}
            value=${Tn(e.user_storage_quota_bytes)}
            onInput=${()=>i(!0)} /></label>
        ${e.user_storage_quota_bytes==null&&e.user_storage_quota_env_fallback_bytes?o`<p class="muted">Effective default: ${j(e.user_storage_quota_env_fallback_bytes)} from CLIPLINE_USER_STORAGE_QUOTA_BYTES.</p>`:null}
      </div>
    </section>

    <section class="settings-section">
      <div class="settings-copy">
        <h2>About page</h2>
        <p>${t?"Edit the public About page shown to all visitors.":"Only the owner can edit the public About page."}</p>
      </div>
      <div class="settings-controls">
        <label class="field"><span>About text</span>
          <textarea class="input" name="about_text" rows="5" maxlength="5000" disabled=${!t}>${e.about_text||""}</textarea>
        </label>
      </div>
    </section>

    <section class="settings-section">
      <div class="settings-copy">
        <h2>Email invites</h2>
        <p>${t?"Configure SMTP so new users can receive password setup links by email.":"Only the owner can edit SMTP invite settings."}</p>
      </div>
      <div class="settings-controls">
        <label class="check-field">
          <input name="smtp_enabled" type="checkbox" checked=${e.smtp_enabled} disabled=${!t} />
          <span>Enable SMTP invites</span>
        </label>
        <label class="field"><span>SMTP host</span>
          <input class="input" name="smtp_host" value=${e.smtp_host||""} placeholder="smtp.example.com" disabled=${!t} /></label>
        <label class="field"><span>SMTP port</span>
          <input class="input" name="smtp_port" type="number" min="1" value=${e.smtp_port??587} disabled=${!t} /></label>
        <label class="field"><span>TLS mode</span>
          <select class="input" name="smtp_tls_mode" disabled=${!t}>
            ${[["starttls","STARTTLS"],["tls","TLS"],["none","None"]].map(([p,u])=>o`<option value=${p} selected=${(e.smtp_tls_mode||"starttls")===p}>${u}</option>`)}
          </select></label>
        <label class="field"><span>SMTP username</span>
          <input class="input" name="smtp_username" value=${e.smtp_username||""} placeholder="Optional" disabled=${!t} /></label>
        <label class="field"><span>SMTP password</span>
          <input class="input" name="smtp_password" type="password"
            placeholder=${e.smtp_password_configured?"Configured; leave blank to keep":"Optional"} disabled=${!t} /></label>
        ${e.smtp_password_configured&&o`<label class="check-field">
          <input name="smtp_password_clear" type="checkbox" disabled=${!t} />
          <span>Clear stored SMTP password</span>
        </label>`}
        <label class="field"><span>From email</span>
          <input class="input" name="smtp_from_email" type="email" value=${e.smtp_from_email||""} placeholder="clips@example.com" disabled=${!t} /></label>
        <label class="field"><span>From name</span>
          <input class="input" name="smtp_from_name" value=${e.smtp_from_name||""} placeholder="Clipline Cloud" disabled=${!t} /></label>
      </div>
    </section>

    <div class="settings-action-row">
      <button class="btn btn-primary" type="submit" disabled=${n}>${S("save",{size:14})} Save settings</button>
    </div>
  </form>`}me();function Ts(e){return`${(e/100).toFixed(e%100===0?0:1)}%`}function Ps(e){switch(e){case"delete_and_retry":return"delete the failed upload and retry from a new session";case"retry":return"retry the current upload request";default:return""}}function Ms({upload:e}){let t=Math.max(0,Math.min(1e4,Number(e.progress_basis_points||0))),a=Ps(e.recovery_action);return o`<div class="job-item">
    <div class="job-title-line">
      <strong class="mono">${e.id}</strong>
      <span class="badge badge-warn">${Ts(t)}</span>
    </div>
    <div class="progress-meter" aria-label="Upload progress"><span style=${`width:${t/100}%`}></span></div>
    <span class="muted">clip ${e.clip_id} — ${j(e.received_size_bytes)} of ${j(e.expected_size_bytes)} — updated ${re(e.updated_at)}</span>
    ${e.failure_reason&&o`<span class="form-error">${e.failure_reason}</span>`}
    ${a&&o`<span class="muted">Recovery: ${a}</span>`}
  </div>`}function Mn({job:e}){return o`<div class="job-item">
    <strong>${e.kind} <span class="mono">${e.id}</span></strong>
    <span class="muted">${e.status} — attempts ${e.attempts}/${e.max_attempts} — updated ${re(e.updated_at)} — target ${e.target_type||""}:${e.target_id||""}</span>
    ${e.last_error&&o`<span class="form-error">${e.last_error}</span>`}
  </div>`}function aa({title:e,items:t,renderItem:a,emptyLabel:n,action:r}){return o`<div class="panel">
    <div class="section-header">
      <h2>${e}</h2>
      <span class="muted">${t.length}</span>
      ${r}
    </div>
    ${t.length?o`<div class="job-list">${t.map(a)}</div>`:o`<p class="muted">${n}</p>`}
  </div>`}function Rn({failedUploads:e,deadJobs:t,recentErrors:a,reload:n}){let[r,s]=h(!1),[i,c]=h(!1),p=async()=>{if(!i){c(!0);try{let d=await C("/api/v1/admin/jobs/recent-errors",{method:"DELETE"}),_=[];d.terminal_jobs_deleted>0&&_.push(`${d.terminal_jobs_deleted} terminal job${d.terminal_jobs_deleted===1?"":"s"} removed`),d.errors_cleared>0&&_.push(`${d.errors_cleared} error${d.errors_cleared===1?"":"s"} cleared`),w(_.length?`${_.join(", ")}.`:"No job errors to clear."),n()}catch(d){w(d instanceof Me?d.message:"Couldn't clear job errors.")}finally{c(!1),s(!1)}}},u=d=>d.length?o`<button class="btn btn-danger" type="button" disabled=${i}
          onClick=${()=>s(!0)}>${S("trash",{size:14})} Clear errors</button>`:null;return o`<div class="section">
    <${aa} title="Failed uploads" items=${e} emptyLabel="No failed uploads."
      renderItem=${d=>o`<${Ms} key=${d.id} upload=${d} />`} />
    <${aa} title="Dead jobs" items=${t} emptyLabel="No dead jobs."
      action=${u(t)}
      renderItem=${d=>o`<${Mn} key=${d.id} job=${d} />`} />
    <${aa} title="Recent job errors" items=${a} emptyLabel="No recent job errors."
      action=${u(a)}
      renderItem=${d=>o`<${Mn} key=${d.id} job=${d} />`} />
    <${be} open=${r} title="Clear job errors?"
      body="Dead jobs are removed and error messages are cleared from the diagnostics lists. Clips and jobs that are still retrying are not affected; new failures will reappear."
      confirmLabel="Clear errors" danger confirmDisabled=${i} onCancel=${()=>s(!1)} onConfirm=${p} />
  </div>`}me();var En={grid:{kind:"grid",label:"Category Grid",description:"Portrait artwork used for this category on the Games page."},video:{kind:"hero",label:"Video Art",description:"Wide artwork shown subtly behind video titles and metadata."},icon:{kind:"icon",label:"Icon",description:"Compact artwork used in Library filters and category management."}};function Dn(e,t,a){return`/api/v1/admin/game-categories/steamgriddb/games/${encodeURIComponent(e)}/artwork/${encodeURIComponent(t)}/${encodeURIComponent(a)}/preview`}function Rs({displayName:e,steamGameId:t,selectedArtworks:a}){return{display_name:e,steamgriddb_game_id:t||null,grid_artwork_id:a?.grid?.id||null,video_artwork_id:a?.video?.id||null,icon_artwork_id:a?.icon?.id||null}}var Es="https://www.steamgriddb.com/profile/preferences/api";function Un(){return o`<div class="steamgriddb-setup-hint muted">
    <p><strong>SteamGridDB is not configured.</strong> Game search and artwork need a free SteamGridDB API key.</p>
    <ol>
      <li>Get a key from <a href=${Es} target="_blank" rel="noopener noreferrer">SteamGridDB → Preferences → API</a>.</li>
      <li>Set it as <code>CLIPLINE_STEAMGRIDDB_API_KEY</code> on the server: on Railway, in the Clipline Cloud service's Variables; with Docker Compose, in your <code>.env</code> file. You can also point <code>CLIPLINE_STEAMGRIDDB_API_KEY_FILE</code> at a secret file.</li>
      <li>Redeploy or restart Clipline Cloud.</li>
    </ol>
  </div>`}function Ds(e,t){return t?e?.steamgriddb_game_id?"Matched":"Not matched":"Not configured"}function Us(e,t,a=""){let n=a.trim().toLocaleLowerCase();return(e||[]).filter(r=>r.id===t?!1:n?[r.display_name,...(r.reported_names||[]).map(s=>s.reported_name)].some(s=>String(s||"").toLocaleLowerCase().includes(n)):!0)}function In(e){return`/admin/game-categories/${encodeURIComponent(e)}`}function Ln({data:e,reload:t,categoryId:a}){let n=e?.categories||[];if(a){let r=n.find(s=>s.id===a);return r?o`<${Ls} key=${r.id} data=${e} reload=${t}
      editing=${r} categories=${n} />`:o`<section class="admin-card">
        <div class="admin-section-heading">
          <div><p class="kicker">Game categories</p><h2>Category not found</h2></div>
          <a class="btn" href="/admin/game-categories">Back to categories</a>
        </div>
        <p class="muted">This category may have been merged or removed.</p>
      </section>`}return o`<section class="admin-card">
    <div class="admin-section-heading"><div><p class="kicker">Library taxonomy</p><h2>Game categories</h2></div></div>
    ${e&&!e.steamgriddb_configured&&o`<${Un} />`}
    ${n.length===0?o`<p class="muted">Categories appear automatically when clips report a game name.</p>`:o`<div class="table-wrap"><table class="lib-table admin-category-table">
        <thead><tr><th>Icon</th><th>Category</th><th>Reported names</th><th>Clips</th><th>SteamGridDB</th><th></th></tr></thead>
        <tbody>${n.map(r=>o`<tr key=${r.id}>
          <td>${r.icon_artwork_url?o`<img class="category-icon-thumb" src=${r.icon_artwork_url} alt="" loading="lazy" />`:o`<span class="category-artwork-empty">—</span>`}</td>
          <td><strong>${r.display_name}</strong></td>
          <td data-label="Reported names"><div class="category-name-chips">${(r.reported_names||[]).map(s=>o`<code>${s.reported_name}</code>`)}</div></td>
          <td data-label="Clips">${r.clip_count}</td>
          <td data-label="SteamGridDB"><span class=${`category-status ${r.steamgriddb_game_id?"is-matched":""}`}>${Ds(r,e?.steamgriddb_configured)}</span></td>
          <td><a class="btn" href=${In(r.id)}>${S("edit",{size:14})} Edit</a></td>
        </tr>`)}</tbody>
      </table></div>`}
  </section>`}function Is({slot:e,config:t,steamGameId:a,selected:n,active:r,results:s,busy:i,error:c,onToggle:p,onClear:u,onSelect:d}){return o`<section class=${`category-artwork-slot artwork-slot-${e}`}>
    <div class="category-artwork-slot-heading">
      <div><strong>${t.label}</strong><small>${t.description}</small></div>
      <div class="actions">
        ${n&&o`<button class="btn btn-small" type="button" onClick=${u}>Clear</button>`}
        ${!r&&o`<button class="btn btn-small" type="button" aria-expanded="false" onClick=${p}>
          ${n?"Change artwork":"Choose artwork"}
        </button>`}
      </div>
    </div>
    ${n&&o`<img class="category-selected-artwork" src=${n.preview_url||Dn(a,t.kind,n.id)} alt="" />`}
    ${r&&o`<div class="category-artwork-browser">
      ${i?o`<small class="muted">Loading artwork…</small>`:""}
      ${c&&o`<small class="field-error">${c}</small>`}
      ${!i&&!c&&s.length===0&&o`<small class="muted">No artwork found for this slot.</small>`}
      ${s.length>0&&o`<small class="muted">Scroll to browse. Click an image to select it.</small>`}
      <div class="category-artwork-grid">
        ${s.map(_=>o`<button type="button"
          class=${`category-artwork-option ${n?.id===_.id?"is-selected":""}`}
          aria-label=${`Select ${t.label} artwork ${_.id}`}
          onClick=${()=>d(_)}>
          <img src=${_.preview_url||Dn(a,_.kind,_.id)} alt="" loading="lazy" />
        </button>`)}
      </div>
    </div>`}
  </section>`}function Ls({data:e,reload:t,editing:a,categories:n}){let[r,s]=h(a.display_name),[i,c]=h(a.display_name),[p,u]=h(a.steamgriddb_game_id||null),[d,_]=h(!1),[l,m]=h([]),[f,$]=h(!1),[v,T]=h(""),[x,L]=h(null),[W,D]=h([]),[U,Q]=h(!1),[ne,X]=h(""),[I,te]=h({grid:a.grid_artwork_id?{id:a.grid_artwork_id,kind:"grid",preview_url:a.grid_artwork_url}:null,video:a.video_artwork_id?{id:a.video_artwork_id,kind:"hero",preview_url:a.video_artwork_url}:null,icon:a.icon_artwork_id?{id:a.icon_artwork_id,kind:"icon",preview_url:a.icon_artwork_url}:null}),[fe,we]=h(""),[oe,ve]=h(""),[_e,ae]=h(!1),[de,ie]=h(null),[ke,Y]=h(!1),De=pt(()=>Us(n,a.id,fe),[n,a.id,fe]),pe=n.find(g=>g.id===oe)||null;P(()=>{if(!e?.steamgriddb_configured||!d||i.trim().length<2){m([]),$(!1),T("");return}let g=!1,E=new AbortController,V=i.trim();$(!0),T("");let le=setTimeout(async()=>{try{let ye=await C(`/api/v1/admin/game-categories/steamgriddb/search?q=${encodeURIComponent(V)}`,{signal:E.signal});g||m(ye||[])}catch(ye){g||(m([]),T(ye.message))}finally{g||$(!1)}},300);return()=>{g=!0,E.abort(),clearTimeout(le)}},[e?.steamgriddb_configured,d,i]),P(()=>{if(!p||!e?.steamgriddb_configured||!x){D([]),X("");return}let g=En[x].kind,E=!1,V=new AbortController;return Q(!0),X(""),C(`/api/v1/admin/game-categories/steamgriddb/games/${encodeURIComponent(p)}/artwork?kind=${encodeURIComponent(g)}`,{signal:V.signal}).then(le=>{E||D(le||[])}).catch(le=>{E||(D([]),X(le.message))}).finally(()=>{E||Q(!1)}),()=>{E=!0,V.abort()}},[e?.steamgriddb_configured,p,x]);function xe(g){u(g.id),c(g.name),s(g.name),_(!1),m([]),L(null),D([]),te({grid:null,video:null,icon:null})}function Ue(){u(null),te({grid:null,video:null,icon:null}),L(null),D([]),_(!0)}async function Ie(g){if(g.preventDefault(),!(!a||_e)){ae(!0);try{await C(`/api/v1/admin/game-categories/${encodeURIComponent(a.id)}`,{method:"PATCH",body:Rs({displayName:r,steamGameId:p,selectedArtworks:I})}),w("Game category updated."),await t()}catch(E){w(E.message)}finally{ae(!1)}}}async function ge(){let g=de;if(ie(null),!(!g||_e)){ae(!0);try{await C(`/api/v1/admin/game-categories/${encodeURIComponent(g.category.id)}/reported-names/${encodeURIComponent(g.name.id)}/separate`,{method:"POST"}),w(`${g.name.reported_name} separated into its own category.`),await t()}catch(E){w(E.message),(E.status===404||E.status===409)&&await t()}finally{ae(!1)}}}async function k(){if(Y(!1),!(!a||!pe||_e)){ae(!0);try{await C(`/api/v1/admin/game-categories/${encodeURIComponent(a.id)}/merge`,{method:"POST",body:{destination_category_id:pe.id}}),w(`${a.display_name} merged into ${pe.display_name}.`),await t(),K(In(pe.id))}catch(g){w(g.message),(g.status===404||g.status===409)&&await t()}finally{ae(!1)}}}return o`<div class="admin-categories-page">
    <form class="admin-card admin-category-editor" onSubmit=${Ie}>
      <div class="admin-section-heading category-editor-heading">
        <a class="category-back-arrow" href="/admin/game-categories" aria-label="Back to game categories">
          ${S("arrowLeft",{size:20})}
        </a>
        <div><p class="kicker">Category settings</p><h2>${a.display_name}</h2></div>
      </div>

      <section class="category-settings-section">
        <h3>Appearance</h3>
        <label class="field"><span>Display name</span>
          <input class="input" maxlength="200" required value=${r}
            onInput=${g=>s(g.target.value)} />
        </label>
      </section>

      <section class="category-settings-section">
        <h3>Game metadata</h3>
        ${e?.steamgriddb_configured?o`<label class="field steamgriddb-search"><span>Find on SteamGridDB</span>
          <input class="input" value=${i} placeholder="Enter the official game title"
            onFocus=${()=>_(!0)}
            onInput=${g=>{c(g.target.value),_(!0)}} />
          ${f&&o`<small class="muted">Searching…</small>`}
          ${v&&o`<small class="field-error">${v}</small>`}
          ${d&&!f&&!v&&i.trim().length>=2&&l.length===0&&o`<small class="muted">No results. Try the full official game title.</small>`}
          ${d&&l.length>0&&o`<div class="steamgriddb-results">
            ${l.map(g=>o`<button type="button" onClick=${()=>xe(g)}>
              <strong>${g.name}</strong><small>#${g.id}${g.verified?" \xB7 verified":""}</small>
            </button>`)}
          </div>`}
          ${p&&o`<span class="steamgriddb-selected">SteamGridDB #${p}
            <button class="btn btn-small" type="button" onClick=${Ue}>Clear match</button>
          </span>`}
        </label>`:o`<${Un} />`}
        ${p&&o`<div class="category-artwork-slots">
          ${Object.entries(En).map(([g,E])=>o`<${Is}
            key=${g}
            slot=${g}
            config=${E}
            steamGameId=${p}
            selected=${I[g]}
            active=${x===g}
            results=${x===g?W:[]}
            busy=${x===g&&U}
            error=${x===g?ne:""}
            onToggle=${()=>{Q(x!==g),D([]),X(""),L(V=>V===g?null:g)}}
            onClear=${()=>te(V=>({...V,[g]:null}))}
            onSelect=${V=>{te(le=>({...le,[g]:V})),L(null),D([]),Q(!1)}} />`)}
        </div>`}
      </section>

      <section class="category-settings-section">
        <h3>Reported names</h3>
        <div class="category-reported-name-list">
          ${(a.reported_names||[]).map(g=>o`<div class="category-reported-name">
            <span><code>${g.reported_name}</code><small>${g.clip_count} clip${g.clip_count===1?"":"s"}</small></span>
            ${a.reported_names.length>1&&o`<button class="btn" type="button" disabled=${_e}
              onClick=${()=>ie({category:a,name:g})}>Separate</button>`}
          </div>`)}
        </div>
      </section>

      <section class="category-settings-section">
        <h3>Merge with another category</h3>
        <p class="muted">All reported names move to the destination. Its display name, SteamGridDB match, and artwork win.</p>
        <label class="field"><span>Search categories</span>
          <input class="input" value=${fe} onInput=${g=>we(g.target.value)} />
        </label>
        <label class="field"><span>Destination</span>
          <select class="input" value=${oe} onChange=${g=>ve(g.target.value)}>
            <option value="">Select a category</option>
            ${De.map(g=>o`<option value=${g.id}>${g.display_name} · ${(g.reported_names||[]).map(E=>E.reported_name).join(", ")}</option>`)}
          </select>
        </label>
        <button class="btn btn-danger" type="button" disabled=${_e||!oe}
          onClick=${()=>Y(!0)}>Merge category</button>
      </section>

      <div class="admin-form-actions">
        <button class="btn btn-primary" type="submit" disabled=${_e}>${S("save",{size:14})} Save changes</button>
      </div>
    </form>

    <${be} open=${!!de} title="Separate this reported name?"
      body=${de?`${de.name.reported_name} will become a new category with no SteamGridDB match or artwork.`:""}
      confirmLabel="Separate" onCancel=${()=>ie(null)} onConfirm=${ge} />
    <${be} open=${ke} title="Merge these categories?"
      body=${a&&pe?`${a.display_name} will disappear. ${(a.reported_names||[]).map(g=>g.reported_name).join(", ")} will move to ${pe.display_name}, whose appearance and metadata will win.`:""}
      confirmLabel="Merge category" danger onCancel=${()=>Y(!1)} onConfirm=${k} />
  </div>`}var An=[["overview","server","Overview"],["users","users","Users"],["categories","film","Game categories"],["settings","sliders","Settings"],["jobs","alert","Jobs"]];function As(e){return e?.role==="admin"||e?.role==="owner"}var Ns={overview:["overview","failedUploads","deadJobs"],users:["users","settings"],settings:["settings"],categories:["categories"],jobs:["failedUploads","deadJobs","recentErrors"]},Bs={overview:"/api/v1/admin/overview",settings:"/api/v1/admin/settings",users:"/api/v1/users",categories:"/api/v1/admin/game-categories",failedUploads:"/api/v1/admin/uploads/failed?limit=50",deadJobs:"/api/v1/admin/jobs/dead?limit=50",recentErrors:"/api/v1/admin/jobs/recent-errors?limit=50"};async function zs(e,t){let a=await Promise.all(Ns[e].map(async n=>[n,await C(Bs[n],{signal:t})]));return Object.fromEntries(a)}function Nn({route:e}){let{user:t}=J(A),a=As(t),n=!!(t&&!a),r=An.some(([$])=>$===e.tab)?e.tab:"overview",[s,i]=h(null),[c,p]=h(0),[u,d]=h({}),_=Pe(async $=>{if(u[r])return u[r];let v=await zs(r,$);return $.aborted||d(T=>({...T,[r]:v})),v},[r,c]),{data:l,error:m}=ze(a?`admin:${r}:${c}`:null,_,u[r]||null),f=()=>{d({}),p($=>$+1)};return P(()=>{n&&(w("Admin access required."),K("/library"))},[n]),a?o`<main class="page">
    <h1>Admin</h1>
    <p class="page-subtitle">Accounts, instance summary, and processing diagnostics.</p>
    <nav class="ad-tabs" aria-label="Admin views">
      ${An.map(([$,v,T])=>o`<a key=${$} class=${`ad-tab ${$===r?"ad-tab-on":""}`}
        href=${$==="categories"?"/admin/game-categories":`/admin?tab=${$}`}
        aria-current=${$===r?"page":void 0}>${S(v,{size:14})} ${T}</a>`)}
    </nav>
    ${m?o`<${se} name="alert" title="Couldn't load admin data" body=${m.message} />`:l?r==="users"?o`<${xn} users=${l.users} settings=${l.settings} currentUser=${t}
          resetLink=${s} setResetLink=${i} reload=${f} />`:r==="settings"?o`<${Pn} settings=${l.settings} isOwner=${t?.role==="owner"} reload=${f} />`:r==="categories"?o`<${Ln} data=${l.categories} reload=${f} categoryId=${e.categoryId} />`:r==="jobs"?o`<${Rn} failedUploads=${l.failedUploads} deadJobs=${l.deadJobs} recentErrors=${l.recentErrors} reload=${f} />`:o`<${Sn} overview=${l.overview} deadJobs=${l.deadJobs} failedUploads=${l.failedUploads} />`:o`<p class="empty-state">Loading admin data…</p>`}
  </main>`:null}me();function Bn(e){let t=String(e||"").trim();return t||null}async function Fs(e){let t=new Headers;t.set("Accept","application/json"),t.set("Content-Type",e.type||"application/octet-stream");let a=qt();a&&t.set("X-CSRF-Token",a);let n=await fetch("/api/v1/me/avatar",{method:"PUT",credentials:"same-origin",headers:t,body:e}),r=await n.json().catch(()=>({}));if(!n.ok)throw new Error(r.error||n.statusText||"Avatar upload failed");return r}function zn(e){A.set({...A.get(),user:e})}function Os({user:e}){let[t,a]=h(!1);async function n(r){if(r.preventDefault(),t)return;a(!0);let s=new FormData(r.currentTarget);try{let i=await C("/api/v1/me/profile",{method:"PATCH",body:{display_name:Bn(s.get("display_name")),bio:Bn(s.get("bio"))}});zn(i),w("Profile saved.")}catch(i){w(i.message)}finally{a(!1)}}return o`<form class="profile-form" onSubmit=${n}>
    <label class="field"><span>Display name</span>
      <input class="input" name="display_name" maxlength="120" value=${e.display_name||""} placeholder=${e.username} /></label>
    <label class="field"><span>Bio</span>
      <textarea class="input" name="bio" rows="5" maxlength="2000" placeholder="Tell people what you upload.">${e.bio||""}</textarea></label>
    <div class="clip-inline-actions">
      <button class="btn btn-primary" type="submit" disabled=${t}>${S("save",{size:14})} Save profile</button>
    </div>
  </form>`}function qs({user:e}){let[t,a]=h(!1);async function n(r){if(r.preventDefault(),t)return;let s=r.currentTarget.elements.avatar?.files?.[0];if(!s){w("Choose an avatar image first.");return}a(!0);try{let i=await Fs(s);zn(i),w("Avatar uploaded.")}catch(i){w(i.message)}finally{a(!1)}}return o`<form class="profile-form" onSubmit=${n}>
    <label class="field"><span>Avatar</span>
      <input name="avatar" type="file" accept="image/png,image/jpeg,image/webp,image/gif" />
      <small>PNG, JPEG, WebP, or GIF. Max 2 MiB.</small></label>
    <div class="clip-inline-actions">
      <button class="btn" type="submit" disabled=${t}>${S("upload",{size:14})} Upload avatar</button>
    </div>
  </form>`}function Fn(){let{user:e}=J(A);return e?o`<main class="page">
    <h1>Profile</h1>
    <p class="page-subtitle">Public identity and avatar.</p>
    <div class="profile-settings-header">
      <${Ne} user=${e} size=${72} />
      <div>
        <h2>${e.display_name||e.username}</h2>
        <p>@${e.username} · ${e.role}</p>
      </div>
    </div>
    <${Os} user=${e} />
    <${qs} user=${e} />
    <div class="profile-public-link">
      <a class="btn" href=${`/u/${encodeURIComponent(e.username)}`}>${S("external",{size:14})} View public profile</a>
    </div>
  </main>`:null}me();async function Gs(e){let t={signal:e},[a,n]=await Promise.all([C("/api/v1/auth/sessions",t),C("/api/v1/auth/device-tokens",t)]);return{sessions:a,deviceTokens:n}}function Vs({item:e,onRevoke:t}){return o`<div class="management-item">
    <div>
      <strong>${e.user_agent||"Unknown browser"}</strong>
      <div class="meta-line">
        <span>${e.ip_address||"Unknown IP"}</span>
        <span>Last used ${re(e.last_used_at||e.created_at)}</span>
        <span>Expires ${re(e.expires_at)}</span>
      </div>
    </div>
    <div class="actions">
      ${e.current&&o`<span class="badge badge-public">Current</span>`}
      <button class="btn btn-danger" type="button" onClick=${()=>t(e)}>${S("x",{size:14})} Revoke</button>
    </div>
  </div>`}function Hs({item:e,onRevoke:t}){let a=!!e.revoked_at;return o`<div class="management-item">
    <div>
      <strong>${e.name}</strong>
      <div class="meta-line">
        <span>Created ${re(e.created_at)}</span>
        <span>Last used ${re(e.last_used_at)}</span>
        ${e.expires_at&&o`<span>Expires ${re(e.expires_at)}</span>`}
        ${a&&o`<span>Revoked ${re(e.revoked_at)}</span>`}
      </div>
    </div>
    <div class="actions">
      <span class=${`badge ${a?"badge-private":"badge-public"}`}>${a?"Revoked":"Active"}</span>
      <button class="btn btn-danger" type="button" disabled=${a} onClick=${()=>t(e)}>${S("x",{size:14})} Revoke</button>
    </div>
  </div>`}function On(){let{user:e}=J(A),[t,a]=h(!1);async function n(m){if(m.preventDefault(),t)return;a(!0);let f=new FormData(m.currentTarget);try{let $=await C("/api/v1/me/change-password",{method:"POST",body:{current_password:String(f.get("current_password")),new_password:String(f.get("new_password"))}});Se($.csrf_token);let v=await C("/api/v1/auth/me");A.set({user:v.user,csrfToken:$.csrf_token,ready:!0}),w("Password changed."),K("/library")}catch($){w($.message)}finally{a(!1)}}let r=o`<form class="profile-form" onSubmit=${n}>
    <h2>Change password</h2>
    <label class="field"><span>Current password</span><input class="input" name="current_password" type="password" autocomplete="current-password" required /></label>
    <label class="field"><span>New password</span><input class="input" name="new_password" type="password" autocomplete="new-password" minlength="8" required /></label>
    <button class="btn btn-primary" type="submit" disabled=${t}>Change password</button>
  </form>`,[s,i]=h(0),{data:c,error:p}=ze(e?.password_change_required?null:s,Gs),[u,d]=h(null),_=()=>i(m=>m+1);async function l(){let m=u;d(null);try{if(m.kind==="session"){if(await C(`/api/v1/auth/sessions/${encodeURIComponent(m.item.id)}`,{method:"DELETE",body:{}}),m.item.current){Se(null),A.set({user:null,csrfToken:null,ready:!0}),w("Current session revoked."),K("/login");return}w("Session revoked.")}else await C(`/api/v1/auth/device-tokens/${encodeURIComponent(m.item.id)}`,{method:"DELETE",body:{}}),w("Device token revoked.");_()}catch(f){w(f.message)}}return e?.password_change_required?o`<main class="page"><h1>Set your password</h1><p>Choose a new password to finish setting up your account.</p>${r}</main>`:p?o`<main class="page"><${se} name="alert" title="Couldn't load account data" body=${p.message} /></main>`:o`<main class="page">
    <h1>Account</h1>
    ${e?.password_change_required&&o`<p class="notice">Set a new password to finish setting up your account.</p>`}
    <p class="page-subtitle">Sessions and device tokens.</p>
    ${r}
    ${c?o`<div class="account-grid">
          <div class="panel">
            <div class="section-header"><h2>Browser sessions</h2><span class="muted">${c.sessions.length} active</span></div>
            ${c.sessions.length?o`<div class="management-list">${c.sessions.map(m=>o`<${Vs} key=${m.id} item=${m}
                  onRevoke=${f=>d({kind:"session",item:f})} />`)}</div>`:o`<p class="muted">No active sessions.</p>`}
          </div>
          <div class="panel">
            <div class="section-header"><h2>Device tokens</h2><span class="muted">${c.deviceTokens.length} total</span></div>
            ${c.deviceTokens.length?o`<div class="management-list">${c.deviceTokens.map(m=>o`<${Hs} key=${m.id} item=${m}
                  onRevoke=${f=>d({kind:"device",item:f})} />`)}</div>`:o`<p class="muted">No device tokens.</p>`}
          </div>
        </div>`:o`<p class="empty-state">Loading account data…</p>`}
    <${be} open=${!!u}
      title=${u?.kind==="session"?"Revoke browser session?":"Revoke device token?"}
      body=${u?.kind==="session"?u.item.current?"This signs you out of the current browser session.":"This signs out that browser session immediately.":"The desktop client using this token will need to reconnect."}
      confirmLabel="Revoke" danger
      onConfirm=${l} onCancel=${()=>d(null)} />
  </main>`}function qn({route:e}){let{user:t}=J(A),a=`/api/v1/public/users/${encodeURIComponent(e.username)}`,{data:n,error:r}=he(a);if(r)return o`<main class="page"><${se} name="alert" title="Profile unavailable" body=${r.message} /></main>`;if(!n)return o`<main class="page"><p class="empty-state">Loading profile…</p></main>`;let s=t&&t.username.toLowerCase()===n.username.toLowerCase(),i=n.clips||[];return o`<main class="page">
    <header class="public-user-header">
      <${Ne} user=${n} size=${72} />
      <div class="public-user-header-body">
        <div class="public-user-title-row">
          <div>
            <h1>${n.display_name||n.username}</h1>
            <p>@${n.username}</p>
          </div>
          ${s&&o`<a class="btn" href="/profile">${S("edit",{size:14})} Edit profile</a>`}
        </div>
        ${n.bio&&o`<p class="public-user-bio">${n.bio}</p>`}
        <p class="meta-line">${n.clip_count} public clip${n.clip_count===1?"":"s"}</p>
      </div>
    </header>
    ${i.length===0?o`<${se} name="film" title="No public clips yet" />`:o`<div class="card-grid">
          ${i.map(c=>o`<${He} key=${c.share_id}
            clip=${{...c,thumbnail_url:Ee(c),media_url:Ve(c)}}
            href=${`/c/${encodeURIComponent(c.share_id)}`} showAuthor=${!1} />`)}
        </div>`}
  </main>`}var Gn="Clipline is a self-hosted clip library for saved gameplay moments.";function Rt(e,t){return o`<div><dt>${e}</dt><dd>${t}</dd></div>`}function Vn(){let{data:e}=he("/api/v1/about",0,{about_text:Gn}),t=e?.about_text||Gn;return o`<main class="page">
    <h1>About</h1>
    <p class="page-subtitle">Clipline Cloud</p>
    <div class="panel about-panel">
      <h2>Clipline Cloud</h2>
      <p class="about-text">${t}</p>
      <dl class="ad-kv">
        ${Rt("Home","Public clips that are ready for discovery.")}
        ${Rt("Unlisted","Shareable by link, but not listed on Home.")}
        ${Rt("Private","Visible only to the clip owner.")}
        ${Rt("Media","Public and unlisted clips are not DRM-protected.")}
      </dl>
    </div>
  </main>`}var Ks={publicLibrary:Zt,publicGame:Zt,games:an,library:ln,clip:Qt,public:Qt,login:kn,resetPassword:Cn,admin:Nn,profile:Fn,account:On,publicUser:qn,about:Vn},Hn=Ye(window.location.pathname,window.location.search).name;function js(){let e=Va();Hn=e.name;let{ready:t,user:a}=J(A),n=t&&Fa(e.name,a);P(()=>{n&&K(`/login?return_to=${encodeURIComponent(window.location.pathname+window.location.search)}`)},[n]);let r=t&&a?.password_change_required&&e.name!=="account";if(P(()=>{r&&K("/account")},[r]),!t&&!bt(e.name)||n||r)return o`<div class="boot">Loading…</div>`;let s=Ks[e.name],i=e.name==="login"||e.name==="resetPassword";return o`<div class="ui" onClick=${Ha}>
    ${!i&&o`<${ja} active=${Gt(e)} route=${e} />`}
    <${s} route=${e} />
    ${!i&&o`<${Wa} active=${Oa(e)} />`}
    <${Ya} />
  </div>`}window.addEventListener("clipline:unauthorized",()=>{Se(null),A.set({user:null,csrfToken:null,ready:!0}),bt(Hn)||K(`/login?return_to=${encodeURIComponent(window.location.pathname+window.location.search)}`)});var Kn=document.querySelector("#app");Kn.textContent="";$a(o`<${js} />`,Kn);(async()=>{try{let e=await C("/api/v1/auth/me");Se(e.csrf_token),A.set({user:e.user,csrfToken:e.csrf_token,ready:!0})}catch{Se(null),A.set({user:null,csrfToken:null,ready:!0})}})();
