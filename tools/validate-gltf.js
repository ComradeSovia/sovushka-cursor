// Optional independent validator. The model never leaves this process.
'use strict';
const fs = require('node:fs');
const validator = require('gltf-validator');
const data = fs.readFileSync('dist/Sovushka.glb');
validator.validateBytes(new Uint8Array(data), {uri:'Sovushka.glb', maxIssues:200}).then(result => {
  const {numErrors, numWarnings, numInfos, numHints, messages} = result.issues;
  console.log({numErrors,numWarnings,numInfos,numHints});
  for (const msg of messages.slice(0,8)) console.log(msg.code, msg.pointer, msg.message);
  fs.mkdirSync('work/rig',{recursive:true});
  fs.writeFileSync('work/rig/validation.json',JSON.stringify(result,null,2));
  if (numErrors || numWarnings) process.exitCode = 1;
});
