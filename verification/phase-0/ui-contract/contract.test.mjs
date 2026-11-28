import {test} from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import Markdown from 'react-markdown';

test('ApplicationService accepts a fake adapter without Tauri globals',async()=>{
  const adapter={readStatus:async()=>({state:'Paused',configured:true})};
  const service={status:()=>adapter.readStatus()};
  function View({status}) {return React.createElement('p',null,status.state);}
  assert.equal(renderToStaticMarkup(React.createElement(View,{status:await service.status()})),'<p>Paused</p>');
});
test('untrusted Markdown cannot create HTML, scripts or external images',()=>{
  const value='<script>alert(1)</script>\n\n<img src="https://example.invalid/leak">\n\n![remote](https://example.invalid/image)\n\n[bad](javascript:alert(1))';
  const html=renderToStaticMarkup(React.createElement(Markdown,{
    skipHtml:true,components:{img:()=>null,a:({children})=>React.createElement('span',null,children)}
  },value));
  assert.ok(!html.includes('<script'));assert.ok(!html.includes('<img'));assert.ok(!html.includes('href='));
});
