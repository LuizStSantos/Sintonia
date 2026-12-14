-- Sintonia Social — programas que se repetem toda semana.
--
-- Uma "recorrência" guarda o que se repete (dias da semana, hora, redes,
-- título e descrição padrão). O SchedulerGoLiveAgent cria sozinho a live da
-- próxima ocorrência com antecedência (RECORRENCIA_ANTECEDENCIA_HORAS), e o
-- operador só muda o título e a descrição daquela live, se quiser.
--
-- Dados antigos continuam valendo: as colunas novas de `lives` são opcionais
-- (NULL = live avulsa, como antes).

CREATE TABLE recorrencias (
    id           TEXT PRIMARY KEY,  -- UUID v4
    title        TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 100),
    description  TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 5000),
    -- Dias da semana ISO separados por vírgula: 1 = segunda ... 7 = domingo.
    dias         TEXT NOT NULL CHECK (length(dias) BETWEEN 1 AND 13),
    -- Hora local do computador/servidor, "HH:MM".
    hora         TEXT NOT NULL CHECK (length(hora) = 5),
    -- Redes com API, separadas por vírgula (youtube, facebook).
    platforms    TEXT NOT NULL,
    auto_publish INTEGER NOT NULL DEFAULT 1 CHECK (auto_publish IN (0, 1)),
    privacy      TEXT NOT NULL DEFAULT 'public'
                 CHECK (privacy IN ('public', 'unlisted', 'private')),
    ativo        INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1)),
    last_error   TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

ALTER TABLE lives ADD COLUMN recorrencia_id TEXT REFERENCES recorrencias (id) ON DELETE SET NULL;
-- Horário "oficial" da ocorrência (não muda se o operador mexer no horário da live).
ALTER TABLE lives ADD COLUMN ocorrencia_em TEXT;

-- Nunca duas lives para a mesma ocorrência.
CREATE UNIQUE INDEX idx_lives_ocorrencia ON lives (recorrencia_id, ocorrencia_em)
    WHERE recorrencia_id IS NOT NULL;
