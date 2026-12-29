package {
    import flash.filesystem.File;
    import flash.filesystem.FileMode;
    import flash.filesystem.FileStream;
    import flash.system.ApplicationDomain;
    import flash.utils.ByteArray;
    import flash.utils.Endian;

    /** Lee BrawlhallaAir.swf y aplica los colores con los nombres actuales. */
    public class AzuColores {
        private static var ids:Object;
        private var d:ByteArray;
        private var S:Array = [""];
        private var M:Array = [null];

        /** datos = "32=c0,c1,...;TeamRed1=c0,..." */
        public static function aplicar(datos:String):void {
            try {
                if (ids == null) ids = leerArchivo();
                if (ids == null) return;
                var cls:Object = ApplicationDomain.currentDomain.getDefinition(ids.clase);
                for each (var parte:String in datos.split(";")) {
                    var kv:Array = parte.split("=");
                    if (kv.length != 2) continue;
                    try {
                        var colores:Array = [];
                        for each (var c:String in String(kv[1]).split(",")) colores.push(uint(c));
                        var clave:String = kv[0];
                        var obj:Object = clave.indexOf("Team") == 0 ? cls[ids.team[clave]] : cls[ids.vector][int(clave)];
                        obj[ids.array] = colores;
                    } catch (uno:Error) { trace("AzuColores " + parte + ": " + uno.message); }
                }
            } catch (e:Error) { trace("AzuColores: " + e.message); }
        }

        private static function leerArchivo():Object {
            var bytes:ByteArray = new ByteArray();
            var f:FileStream = new FileStream();
            f.open(File.applicationDirectory.resolvePath("BrawlhallaAir.swf"), FileMode.READ);
            f.readBytes(bytes);
            f.close();
            var firma:String = bytes.readUTFBytes(3);
            var body:ByteArray = new ByteArray();
            bytes.position = 8;
            bytes.readBytes(body);
            if (firma == "CWS") body.uncompress();
            else if (firma != "FWS") return null;
            body.endian = Endian.LITTLE_ENDIAN;
            body.position = int((5 + (body[0] >> 3) * 4 + 7) / 8) + 4;
            while (body.bytesAvailable >= 2) {
                var head:uint = body.readUnsignedShort();
                var len:uint = head & 63;
                if (len == 63) len = body.readUnsignedInt();
                var code:uint = head >> 6;
                var fin:uint = body.position + len;
                if (code == 82 || code == 72) {
                    if (code == 82) {
                        body.position += 4;
                        while (body.readByte() != 0) {}
                    }
                    var abc:ByteArray = new ByteArray();
                    body.readBytes(abc, 0, fin - body.position);
                    var r:Object = new AzuColores().leerAbc(abc);
                    if (r != null) return r;
                }
                body.position = fin;
            }
            return null;
        }

        private function u8():uint { return d.readUnsignedByte(); }
        private function u30():uint {
            var v:uint = 0;
            for (var s:int = 0; s < 35; s += 7) {
                var b:uint = u8();
                v |= (b & 127) << s;
                if (b < 128) break;
            }
            return v;
        }
        private function saltar(n:uint):void { while (n-- > 0) u30(); }
        private function nombre(i:uint):String { return M[i] == null ? "" : S[M[i].name]; }

        private function traits():Array {
            var out:Array = [];
            for (var n:uint = u30(); n > 0; n--) {
                var name:uint = u30();
                var kind:uint = u8();
                u30();
                var tipo:uint = 0;
                if ((kind & 15) == 0 || (kind & 15) == 6) {
                    tipo = u30();
                    if (u30() != 0) u8();
                } else u30();
                if (kind & 0x40) saltar(u30());
                out.push({name: name, kind: kind & 15, tipo: tipo});
            }
            return out;
        }

        private function leerAbc(abc:ByteArray):Object {
            d = abc;
            d.position = 4;
            var i:uint, n:uint, k:uint;
            for (n = u30(), i = 1; i < n; i++) u30();              // int
            for (n = u30(), i = 1; i < n; i++) u30();              // uint
            n = u30(); if (n > 1) d.position += 8 * (n - 1);        // double
            for (n = u30(), i = 1; i < n; i++) { var l:uint = u30(); S.push(d.readUTFBytes(l)); }
            if (S.indexOf("TeamRed1") < 0) return null;
            for (n = u30(), i = 1; i < n; i++) { u8(); u30(); }     // namespace
            for (n = u30(), i = 1; i < n; i++) saltar(u30());       // ns set
            for (n = u30(), i = 1; i < n; i++) {                    // multiname
                k = u8();
                var m:Object = {kind: k, name: 0, base: 0};
                if (k == 7 || k == 13) { u30(); m.name = u30(); }
                else if (k == 9 || k == 14) { m.name = u30(); u30(); }
                else if (k == 15 || k == 16) m.name = u30();
                else if (k == 27 || k == 28) u30();
                else if (k == 29) { m.base = u30(); saltar(u30()); }
                M.push(m);
            }
            for (n = u30(), i = 0; i < n; i++) {                    // métodos
                var params:uint = u30();
                saltar(params + 2);
                var flags:uint = u8();
                if (flags & 8) for (k = u30(); k > 0; k--) { u30(); u8(); }
                if (flags & 0x80) saltar(params);
            }
            for (n = u30(), i = 0; i < n; i++) { u30(); saltar(u30() * 2); }
            var clases:Array = [];
            for (n = u30(), i = 0; i < n; i++) {
                var c:Object = {name: u30()};
                u30();
                if (u8() & 8) u30();
                saltar(u30());
                u30();
                c.campos = traits();
                clases.push(c);
            }
            for each (var cl:Object in clases) { u30(); cl.statics = traits(); }
            for (n = u30(), i = 0; i < n; i++) { u30(); traits(); }
            for (n = u30(), i = 0; i < n; i++) {                    // cuerpos
                saltar(5);
                var largo:uint = u30();
                var inicio:uint = d.position;
                d.position = inicio + largo;
                for (k = u30(); k > 0; k--) saltar(5);
                traits();
                var sigue:uint = d.position;
                var r:Object = buscar(inicio, inicio + largo, clases);
                if (r != null) return r;
                d.position = sigue;
            }
            return null;
        }

        private function instrucciones(inicio:uint, fin:uint):Array {
            var out:Array = [];
            d.position = inicio;
            while (d.position < fin) {
                var op:uint = u8(), a:uint = 0;
                if (op >= 0x0c && op <= 0x1a) d.position += 3;
                else switch (op) {
                    case 0x1b: d.position += 3; var n:uint = u30(); d.position += 3 * (n + 1); break;
                    case 0x04: case 0x05: case 0x06: case 0x08: case 0x25: case 0x2c: case 0x2d: case 0x2e:
                    case 0x2f: case 0x31: case 0x40: case 0x41: case 0x42: case 0x49: case 0x53: case 0x55:
                    case 0x56: case 0x58: case 0x59: case 0x5a: case 0x5d: case 0x5e: case 0x5f: case 0x60:
                    case 0x61: case 0x62: case 0x63: case 0x66: case 0x68: case 0x6a: case 0x6c: case 0x6d:
                    case 0x6e: case 0x6f: case 0x80: case 0x86: case 0x92: case 0x94: case 0xb2: case 0xc2:
                    case 0xc3: case 0xf0: case 0xf1: a = u30(); break;
                    case 0x32: case 0x43: case 0x44: case 0x45: case 0x46: case 0x4a: case 0x4c: case 0x4e:
                    case 0x4f: a = u30(); u30(); break;
                    case 0x24: case 0x65: a = u8(); break;
                    case 0xef: u8(); u30(); u8(); u30(); break;
                }
                out.push({op: op, a: a});
            }
            return out;
        }

        private function buscar(inicio:uint, fin:uint, clases:Array):Object {
            var ins:Array = instrucciones(inicio, fin);
            var team:Object = {};
            var dueno:String = null;
            for each (var color:String in ["Red", "Blue", "Yellow", "Purple"]) {
                for (var num:int = 1; num <= 4; num++) {
                    var slot:String = "Team" + color + num;
                    var at:int = -1, j:int;
                    for (j = 0; j < ins.length; j++)
                        if (ins[j].op == 0x2c && S[ins[j].a] == slot) { at = j; break; }
                    if (at < 0) return null;
                    for (j = at - 1; j >= 0; j--)
                        if (ins[j].op == 0x60 && nombre(ins[j].a) != "StringMap") { dueno = nombre(ins[j].a); break; }
                    for (j = at; j < ins.length; j++)
                        if (ins[j].op == 0x61 || ins[j].op == 0x68) { team[slot] = nombre(ins[j].a); break; }
                }
            }
            for each (var c:Object in clases) {
                if (nombre(c.name) != dueno) continue;
                var vector:String = null, array:String = null;
                for each (var t:Object in c.statics)
                    if ((t.kind == 0 || t.kind == 6) && M[t.tipo] != null && M[t.tipo].kind == 29 && nombre(M[t.tipo].base) == "Vector")
                        vector = nombre(t.name);
                for each (var f:Object in c.campos)
                    if ((f.kind == 0 || f.kind == 6) && nombre(f.tipo) == "Array") array = nombre(f.name);
                if (vector != null && array != null)
                    return {clase: dueno, vector: vector, array: array, team: team};
            }
            return null;
        }
    }
}
