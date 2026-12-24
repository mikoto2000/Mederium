import type {
  ResourceApplicationService,
  World,
} from "./resourceApplication.js";
import type { ResourceCommand } from "./ResourceManagement.js";

export function ObservationCreation({
  world,
  service,
  command,
  disabled,
}: {
  world: World;
  service: ResourceApplicationService;
  command: ResourceCommand;
  disabled: boolean;
}) {
  return (
    <details className="settings-card">
      <summary>世界と場を追加</summary>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = event.currentTarget;
          const entries = new FormData(form);
          const name = String(entries.get("name") ?? "").trim();
          const placeName = String(entries.get("placeName") ?? "").trim();
          if (!name || !placeName) return;
          const worldId = crypto.randomUUID();
          void command(
            () =>
              service.createObservationWorld(
                {
                  id: worldId,
                  revision: 0,
                  intervalSeconds: 180,
                  name,
                  markdown: name,
                },
                {
                  id: crypto.randomUUID(),
                  revision: 0,
                  worldId,
                  name: placeName,
                  markdown: placeName,
                },
              ),
            "世界と最初の場を登録しました。",
            undefined,
            false,
          ).then((saved) => {
            if (saved) form.reset();
          });
        }}
      >
        <fieldset disabled={disabled}>
          <legend>別の世界</legend>
          <label>
            新しい世界の名前
            <input name="name" required />
          </label>
          <label>
            最初の場の名前
            <input name="placeName" required />
          </label>
          <button type="submit">世界を追加</button>
        </fieldset>
      </form>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = event.currentTarget;
          const name = String(new FormData(form).get("name") ?? "").trim();
          if (!name) return;
          void command(
            () =>
              service.savePlace({
                id: crypto.randomUUID(),
                revision: 0,
                worldId: world.id,
                name,
                markdown: name,
              }),
            "この世界に場を登録しました。",
            undefined,
            false,
          ).then((saved) => {
            if (saved) form.reset();
          });
        }}
      >
        <fieldset disabled={disabled}>
          <legend>{world.name}の場</legend>
          <label>
            新しい場の名前
            <input name="name" required />
          </label>
          <button type="submit">場を追加</button>
        </fieldset>
      </form>
    </details>
  );
}
