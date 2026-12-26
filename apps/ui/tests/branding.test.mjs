import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
const root = new URL('../../../', import.meta.url);
const read = p => fs.readFileSync(new URL(p,root));
const text = p => read(p).toString('utf8');
test('Versions agree across desktop app, installer metadata and Cargo workspace',()=>{
 const version=JSON.parse(text('apps/ui/package.json')).version;
 for(const app of ['ui','installer']) for(const file of ['package.json','package-lock.json','src-tauri/tauri.conf.json']){
  const data=JSON.parse(text(`apps/${app}/${file}`));assert.equal(data.version,version);
  if(data.packages)assert.equal(data.packages[''].version,version);
 }
 assert.match(text('Cargo.toml'),new RegExp('\\[workspace\\.package\\]\\s+version = "'+version.replace(/\./g,'\\.')+'"'));
});
test('Packaged app and tray icons are RGBA PNGs with valid dimensions',()=>{
 for(const [name,size] of [['32x32.png',32],['128x128.png',128],['128x128@2x.png',256],['tray.png',128]]){
  const b=read(`apps/ui/src-tauri/icons/${name}`);assert.equal(b.readUInt32BE(16),size);assert.equal(b.readUInt32BE(20),size);
  assert.equal(b[25],6,`${name} is RGBA for Tauri packaging`);
 }
 const iconPath='apps/ui/src-tauri/icons/icon.ico';
 // The native desktop client and installer embed this ICO, not the legacy root icon.
 for(const path of ['apps/desktop/build.rs','apps/installer/src-tauri/build.rs']){
  assert.ok(text(path).includes('ui/src-tauri/icons/icon.ico'));
 }
 const ico=read(iconPath);
 assert.equal(ico.readUInt16LE(2),1);
 const count=ico.readUInt16LE(4);
 const sizes=Array.from({length:count},(_,i)=>{
  const pos=6+16*i;
  assert.equal(ico[pos],ico[pos+1]);
  const length=ico.readUInt32LE(pos+8), offset=ico.readUInt32LE(pos+12);
  assert.ok(length>0 && offset>=6+16*count && offset+length<=ico.length);
  return ico[pos]||256;
 });
 assert.deepEqual(sizes.sort((a,b)=>a-b),[16,24,32,48,64,128,256]);
 const icns=read('apps/ui/src-tauri/icons/icon.icns');assert.equal(icns.toString('ascii',0,4),'icns');assert.equal(icns.readUInt32BE(4),icns.length);
});
test('Beta defaults preserve explicitly saved stable preferences',()=>{
 const api=text('apps/ui/src/lib/api.ts');
 assert.ok(api.includes('update_channel: value?.update_channel === "stable" ? "stable" : "beta"'));
 assert.ok(api.includes('browserUpdateInfo(channel: UpdateChannel = "beta")'));
 assert.ok(text('apps/ui/src-tauri/src/state.rs').includes('pub use nimbo_desktop_core::state::*;'));
 const rust=text('crates/desktop-core/src/state.rs');
 assert.match(rust,/pub enum UpdateChannel \{\s+Stable,\s+#\[default\]\s+Beta,/);
 assert.ok(rust.includes('fn beta_upgrade_preserves_explicit_stable_channel'));
});
