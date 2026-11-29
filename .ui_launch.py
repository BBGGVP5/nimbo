import json
p=r'C:\Users\Danila\AndroidStudioProjects\Nimbo\.claude\launch.json'
d=json.load(open(p,encoding='utf-8'))
ui=r'C:\Users\Danila\AndroidStudioProjects\Nimbo\.build\release-1.3.0\apps\ui'
if not any(c['name']=='nimbo-ui-release' for c in d['configurations']):
    d['configurations'].append({"name":"nimbo-ui-release","runtimeExecutable":"npm","runtimeArgs":["--prefix",ui,"run","dev","--","--port","1421","--strictPort"],"port":1421})
json.dump(d,open(p,'w',encoding='utf-8'),indent=2,ensure_ascii=False)
print('ok')
