-- "Direcionamentos" saíram da tela: fica uma lista única de cargos-alvo.
-- Os direcionamentos viram um só ("Cargos-alvo"), com a união, sem repetir,
-- dos cargos de todos eles (o nome de cada um também vira cargo, como o
-- matching já fazia), das competências em foco e dos objetivos. A tabela e
-- as colunas continuam as mesmas (compatível com backups antigos).
UPDATE career_directions
SET roles_json = (
        SELECT coalesce(json_group_array(role), '[]') FROM (
            SELECT role, min(position) AS position FROM (
                SELECT trim(j.value) AS role, d.sort_order * 100000 + d.id * 100 + j.key AS position
                FROM career_directions d, json_each(d.roles_json) j
                WHERE json_valid(d.roles_json) AND trim(j.value) <> ''
                UNION ALL
                SELECT trim(d.name), d.sort_order * 100000 + d.id * 100 + 99
                FROM career_directions d
                WHERE trim(d.name) <> '' AND lower(trim(d.name)) <> 'cargos-alvo'
            )
            GROUP BY lower(role)
            ORDER BY position
        )
    ),
    focus_skills_json = (
        SELECT coalesce(json_group_array(skill), '[]') FROM (
            SELECT skill, min(position) AS position FROM (
                SELECT trim(j.value) AS skill, d.sort_order * 100000 + d.id * 100 + j.key AS position
                FROM career_directions d, json_each(d.focus_skills_json) j
                WHERE json_valid(d.focus_skills_json) AND trim(j.value) <> ''
            )
            GROUP BY lower(skill)
            ORDER BY position
        )
    ),
    objective = (
        SELECT group_concat(text, char(10)) FROM (
            SELECT CASE
                       WHEN (SELECT count(*) FROM career_directions) > 1
                           THEN trim(d.name) || ': ' || trim(d.objective)
                       ELSE trim(d.objective)
                   END AS text
            FROM career_directions d
            WHERE d.objective IS NOT NULL AND trim(d.objective) <> ''
            ORDER BY d.sort_order, d.id
        )
    ),
    name = 'Cargos-alvo',
    priority = 1,
    sort_order = 0
WHERE id = (SELECT id FROM career_directions ORDER BY sort_order, id LIMIT 1);

DELETE FROM career_directions
WHERE id <> (SELECT id FROM career_directions WHERE name = 'Cargos-alvo' ORDER BY sort_order, id LIMIT 1);
