import { htmlRegistro } from "../ui/registro.js";
import assert from "node:assert/strict";

// aberto: botão "Recolher registro" no cabeçalho
const aberto = htmlRegistro(null, []);
assert.match(aberto, /data-acao="registro" aria-expanded="true" aria-label="Recolher registro"/);
assert.match(aberto, /O registro de cada gravação aparece aqui\./);

// recolhido: só o botão rotulado "Abrir registro" e o nome do painel
const recolhido = htmlRegistro(null, [], true);
assert.match(recolhido, /<button type="button"[^>]*data-acao="registro" aria-expanded="false" aria-label="Abrir registro"/);
assert.match(recolhido, /id="reg-titulo"/, "o aside continua com nome");
assert.doesNotMatch(recolhido, /class="cab"|class="reg"/);

console.log("registro ok");
